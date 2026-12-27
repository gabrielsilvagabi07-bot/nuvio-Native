//! Off-frame alignment job for a selected sidecar. The parent owns selection
//! identity, cached scripts, and the lock shared with their publication.

use super::{state, State, SETTLED};
use crate::player::{
    self,
    subtitle_sync::{self, Status},
};

use plx_playback_contract::demux::AudioAnalysis;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

static AUDIO_PENDING: AtomicBool = AtomicBool::new(false);

pub(in crate::player) fn take_audio_analysis(
    attempt: plx_playback_contract::AttemptId,
) -> Option<AudioAnalysis> {
    if !AUDIO_PENDING.load(Ordering::Acquire) {
        return None;
    }
    let mut st = state();
    let job = st
        .sync
        .as_mut()
        .filter(|job| job.address.attempt.contract_id() == attempt)?;
    let audio = job.audio.take();
    AUDIO_PENDING.store(false, Ordering::Release);
    audio
}

fn listen(
    address: SyncAddress,
    generation: u64,
    script: &std::sync::Arc<[u8]>,
    playhead_ms: i64,
) -> Status {
    let (tx, rx) = mpsc::sync_channel(32);
    {
        let mut st = state();
        if st.generation != generation {
            return Status::NeedsReference;
        }
        let Some(job) = st.sync.as_mut().filter(|job| job.address == address) else {
            return Status::NeedsReference;
        };
        job.audio = Some(tx);
        AUDIO_PENDING.store(true, Ordering::Release);
    }
    let deadline = Instant::now() + Duration::from_secs(85);
    let mut windows = Vec::with_capacity(1_120);
    while windows.len() < 1_120 && Instant::now() < deadline {
        if !state()
            .sync
            .as_ref()
            .is_some_and(|job| job.address == address)
        {
            break;
        }
        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(sample) if sample.start_ms >= playhead_ms - 1_000 => windows.push(sample),
            Ok(_) | Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    subtitle_sync::analyze_speech(script, &windows)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct SyncAddress {
    attempt: crate::route::RouteStartAttempt,
    seek_epoch: u32,
    stream: i64,
}

pub(super) struct SyncJob {
    pub(super) address: SyncAddress,
    pub(super) status: Status,
    pub(super) landed: bool,
    pub(super) audio: Option<AudioAnalysis>,
}

/// The embedded and external clocks are directly comparable on a direct Feed
/// attempt. Remux and URI use other timebases or do not expose reference cues.
pub fn sync_supported(ps: &crate::route::PlaybackSession) -> bool {
    ps.attempt_view().backend() == Some(player::attempt_view::Backend::Feed)
        && crate::route::subtitle_presenter(ps) == crate::route::SubtitlePresenter::Client
}

pub(super) fn sync_address(ps: &crate::route::PlaybackSession) -> Option<SyncAddress> {
    if !sync_supported(ps) {
        return None;
    }
    Some(SyncAddress {
        attempt: ps.attempt_view().attempt()?,
        seek_epoch: ps.readout().seek_epoch(),
        stream: crate::route::cur_sub_sid(ps),
    })
}

fn eligible_reference(stream: &plx_data::metadata::Stream) -> bool {
    !stream.external
        && !stream.forced
        && !stream.sdh
        && !plx_data::metadata::sub_layout::is_image_sub_codec(&stream.codec)
}

/// The app calls this through CommitTrack. Capture immutable cue data, release
/// the stores, then run one bounded analysis away from the frame and demux.
pub fn request_sync(
    ps: &crate::route::PlaybackSession,
    item: &plx_data::metadata::PlayingItem,
    stream_id: i64,
) {
    use plx_data::metadata::{lang_matches, sub_render_ordinal};
    let Some(address) = sync_address(ps).filter(|a| a.stream == stream_id) else {
        return;
    };
    if item.sid != crate::route::cur_sid(ps) || item.rk != crate::route::cur_rk(ps) {
        return;
    }
    let Some(target) = item
        .subs
        .iter()
        .find(|s| s.id == stream_id && s.sidecar_renderable() && !s.forced)
    else {
        return;
    };
    let mut st = state();
    if st.sync_worker_running
        || !st.want.as_ref().is_some_and(|s| {
            s.stream_id == stream_id && s.server == item.sid && s.key == target.key
        })
    {
        return;
    }
    let update = |st: &mut State, status| {
        st.sync = Some(SyncJob {
            address,
            status,
            landed: false,
            audio: None,
        });
    };
    if !player::subtitle_timing().is_original() {
        update(&mut st, Status::ManualOffset);
        return;
    }
    let script = st.loaded.as_ref().and_then(|(selection, content)| {
        if st.want.as_ref() != Some(selection) {
            return None;
        }
        let player::ass::Content::Script { bytes, .. } = &content.source.content else {
            return None;
        };
        Some(bytes.clone())
    });
    let Some(script) = script else {
        update(&mut st, Status::NeedsReference);
        return;
    };
    let generation = st.generation;
    drop(st);

    // Prefer dialogue in the same language, then any full text track on this file.
    let reference = [true, false].into_iter().find_map(|same_language| {
        item.subs
            .iter()
            .enumerate()
            .filter(|(_, track)| {
                eligible_reference(track)
                    && lang_matches(&target.lang_code, &track.lang_code) == same_language
            })
            .take(32)
            .find_map(|(i, _)| {
                player::ass_source::sync_reference(sub_render_ordinal(&item.subs, i))
                    .filter(|events| !events.is_empty())
            })
    });
    let playhead = player::playpos_ns(ps).filter(|_| {
        player::seen_frame(ps) == Some(true) && !ps.readout().seeking() && !player::loading(ps)
    });
    let mut st = state();
    let Some(playhead) = playhead else {
        update(&mut st, Status::NeedsReference);
        return;
    };
    update(&mut st, Status::Working);
    st.sync_worker_running = true;
    drop(st);
    if !plx_base::task::spawn_small("subtitle sync", move || {
        plx_base::task::yield_to_frame_thread();
        let at = playhead / 1_000_000;
        let mut status = reference.map_or(Status::NeedsReference, |events| {
            subtitle_sync::analyze(&script, &events, at)
        });
        if matches!(status, Status::NeedsReference | Status::NoMatch) {
            let speech = listen(address, generation, &script, at);
            if speech != Status::NeedsReference {
                status = speech;
            }
        }
        let mut st = state();
        st.sync_worker_running = false;
        if st.generation == generation {
            if let Some(job) = st
                .sync
                .as_mut()
                .filter(|j| j.address == address && j.status == Status::Working)
            {
                job.audio = None;
                AUDIO_PENDING.store(false, Ordering::Release);
                job.status = status;
            }
        }
        AUDIO_PENDING.store(false, Ordering::Release);
        SETTLED.notify_all();
        drop(st);
        plx_machine::present::wake_from_worker();
    }) {
        let mut st = state();
        st.sync_worker_running = false;
        update(&mut st, Status::NeedsReference);
    }
}

/// Editing the manual delay returns control to the manual clock and retires
/// any pending automatic correction.
pub fn clear_sync() {
    state().sync = None;
    AUDIO_PENDING.store(false, Ordering::Release);
}

pub fn undo_sync(ps: &crate::route::PlaybackSession, stream_id: i64) {
    if crate::route::cur_sub_sid(ps) == stream_id {
        clear_sync();
    }
}

/// Deliver a completed reply only on the same attempt, before any intervening
/// seek. After acceptance, seeking on that attempt keeps the clock correction.
pub fn deliver_sync(ps: &mut crate::route::PlaybackSession) {
    let status = if ps.attempt_view().attempt().is_some() && sync_supported(ps) {
        let mut st = state();
        match (&mut st.sync, sync_address(ps)) {
            (Some(job), Some(now))
                if job.address.attempt == now.attempt
                    && job.address.stream == now.stream
                    && (job.landed
                        || (job.address.seek_epoch == now.seek_epoch
                            && !ps.readout().seeking())) =>
            {
                job.landed = job.status != Status::Working;
                job.status
            }
            _ => {
                st.sync = None;
                AUDIO_PENDING.store(false, Ordering::Release);
                Status::Idle
            }
        }
    } else {
        Status::Idle
    };
    if ps.readout().subtitle_sync() != status {
        ps.step_readout(player::readout::ReadoutEvent::SubtitleSync(status));
    }
}

/// Read the correction from the current selection, so a selection committed
/// after the readout was delivered cannot use the previous subtitle's offset.
pub(in crate::player) fn sync_clock(
    ps: &crate::route::PlaybackSession,
    clock_ns: i64,
) -> Option<i64> {
    // An embedded-reference fit can finish after a dialogue analysis. Never apply both clocks.
    if !player::subtitle_timing().is_original() || !matches!(
        ps.readout().subtitle_sync(),
        Status::Applied(_) | Status::Mapped(_)
    ) {
        return Some(clock_ns);
    }
    let Some(address) = sync_address(ps) else {
        return Some(clock_ns);
    };
    let st = state();
    match &st.sync {
        Some(job)
            if job.landed
                && job.address.attempt == address.attempt
                && job.address.stream == address.stream =>
        {
            match job.status {
                Status::Applied(offset) => Some(clock_ns.saturating_sub(offset * 1_000_000)),
                Status::Mapped(map) => map.subtitle_ns(clock_ns),
                _ => Some(clock_ns),
            }
        }
        _ => Some(clock_ns),
    }
}
