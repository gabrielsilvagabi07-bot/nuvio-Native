#![no_main]

use libfuzzer_sys::fuzz_target;
use plxnative_fuzz as _;

#[path = "../src/livetv_import.rs"]
mod livetv_import;

fuzz_target!(|data: &[u8]| livetv_import::check(data));
