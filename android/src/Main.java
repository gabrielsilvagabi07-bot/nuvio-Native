package app.nuvio.nativeplayer;

import static app.nuvio.nativeplayer.Api.*;

import android.app.*;
import android.content.*;
import android.content.res.Configuration;
import android.graphics.*;
import android.graphics.drawable.*;
import android.media.*;
import android.net.Uri;
import android.os.*;
import android.util.LruCache;
import android.view.*;
import android.widget.*;
import java.util.*;
import java.util.concurrent.*;
import org.json.*;

public class Main extends Activity {
  static final int BG = 0xff1c1d1e,
      PANEL = 0x29ffffff,
      INK = 0xfff5f5ff,
      DIM = 0xffbcbccc,
      LILAC = 0xffc7bcff;
  final ExecutorService io = Executors.newFixedThreadPool(5);
  final ExecutorService art = Executors.newFixedThreadPool(4);
  final LruCache<String, Bitmap> cache =
      new LruCache<String, Bitmap>(16000) {
        protected int sizeOf(String k, Bitmap v) {
          return v.getByteCount() / 1024;
        }
      };
  SharedPreferences prefs;
  LinearLayout body, nav;
  ScrollView scroll;
  String profile, section = "Início";
  int generation;
  boolean tv;
  Glass navigation;
  Dialog pickerDialog;

  void icon(TextView view, int id, String description) {
    Drawable drawable = getDrawable(id);
    drawable.setBounds(0, 0, dp(19), dp(19));
    view.setText("");
    view.setContentDescription(description);
    view.setCompoundDrawables(drawable, null, null, null);
    pad(view, 11, 4);
  }

  void layoutPicker() {
    if (pickerDialog == null) return;
    Window w = pickerDialog.getWindow();
    w.setGravity(wide() ? Gravity.END | Gravity.CENTER_VERTICAL : Gravity.BOTTOM);
    w.setLayout(
        (int) (getResources().getDisplayMetrics().widthPixels * (wide() ? .64 : 1)),
        (int) (getResources().getDisplayMetrics().heightPixels * (wide() ? .96 : .9)));
  }

  @Override
  public void onConfigurationChanged(Configuration c) {
    super.onConfigurationChanged(c);
    layoutPicker();
    if (navigation != null) nav.post(navigation::refresh);
  }

  Dialog player;
  VideoView video;
  String progress;
  boolean prepared, resume, foreground;
  MediaPlayer media;

  int dp(int n) {
    return Math.round(n * getResources().getDisplayMetrics().density);
  }

  LinearLayout box(boolean vertical) {
    LinearLayout b = new LinearLayout(this);
    b.setOrientation(vertical ? LinearLayout.VERTICAL : LinearLayout.HORIZONTAL);
    b.setGravity(vertical ? Gravity.START : Gravity.CENTER_VERTICAL);
    return b;
  }

  GradientDrawable shape(int color, int radius) {
    GradientDrawable d = new GradientDrawable();
    d.setCornerRadius(dp(radius));
    d.setColor(color);
    return d;
  }

  void pad(View v, int h, int y) {
    v.setPadding(dp(h), dp(y), dp(h), dp(y));
  }

  TextView text(String s, int size, int color) {
    TextView t = new TextView(this);
    t.setText(s);
    t.setTextSize(size);
    t.setTextColor(color);
    if (size >= 17) t.setTypeface(Typeface.DEFAULT_BOLD);
    pad(t, 6, 6);
    return t;
  }

  void action(View v, Runnable r, int color, int radius) {
    v.setFocusable(true);
    v.setOnClickListener(x -> r.run());
    StateListDrawable bg = new StateListDrawable();
    for (int state : new int[] {android.R.attr.state_pressed, android.R.attr.state_focused}) {
      GradientDrawable d = shape(0x77ffffff, radius);
      d.setStroke(dp(2), Color.WHITE);
      bg.addState(new int[] {state}, d);
    }
    bg.addState(new int[] {}, shape(color, radius));
    v.setBackground(bg);
  }

  TextView button(LinearLayout parent, String s, Runnable r) {
    TextView t = text(s, 14, INK);
    t.setGravity(Gravity.CENTER);
    t.setMinHeight(dp(46));
    action(t, r, s.equals(section) ? 0x52ffffff : parent == nav ? Color.TRANSPARENT : PANEL, 24);
    pad(t, 16, 6);
    LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(-2, -2);
    lp.setMargins(dp(3), dp(3), dp(3), dp(3));
    parent.addView(t, lp);
    return t;
  }

  LinearLayout rail(LinearLayout parent) {
    HorizontalScrollView h = new HorizontalScrollView(this);
    h.setHorizontalScrollBarEnabled(false);
    LinearLayout row = box(false);
    h.addView(row);
    parent.addView(h, -1, -2);
    return row;
  }

  void notice(String s) {
    Toast.makeText(this, s, Toast.LENGTH_LONG).show();
  }

  interface Work<T> {
    T run() throws Exception;
  }

  interface Result<T> {
    void show(T value);
  }

  <T> void fetch(Work<T> w, Result<T> ok, Runnable failed) {
    int token = generation;
    io.execute(
        () -> {
          try {
            T value = w.run();
            runOnUiThread(
                () -> {
                  if (token == generation) ok.show(value);
                });
          } catch (Exception e) {
            runOnUiThread(
                () -> {
                  if (token == generation) failed.run();
                });
          }
        });
  }

  void picture(ImageView v, String url) {
    v.setTag(url);
    v.setImageDrawable(null);
    if (!web(url)) return;
    Bitmap hit = cache.get(url);
    if (hit != null) {
      v.setImageBitmap(hit);
      return;
    }
    art.execute(
        () -> {
          try {
            byte[] data = read(url);
            BitmapFactory.Options o = new BitmapFactory.Options();
            o.inJustDecodeBounds = true;
            BitmapFactory.decodeByteArray(data, 0, data.length, o);
            o.inJustDecodeBounds = false;
            o.inSampleSize = 1;
            while (Math.max(o.outWidth, o.outHeight) / o.inSampleSize > 960) o.inSampleSize *= 2;
            Bitmap b = BitmapFactory.decodeByteArray(data, 0, data.length, o);
            if (b != null) {
              cache.put(url, b);
              runOnUiThread(
                  () -> {
                    if (url.equals(v.getTag())) v.setImageBitmap(b);
                  });
            }
          } catch (Exception ignored) {
          }
        });
  }

  @Override
  public void onCreate(Bundle state) {
    super.onCreate(state);
    tv =
        (getResources().getConfiguration().uiMode & Configuration.UI_MODE_TYPE_MASK)
                == Configuration.UI_MODE_TYPE_TELEVISION
            || getPackageManager().hasSystemFeature("android.software.leanback")
            || (wide() && !getPackageManager().hasSystemFeature("android.hardware.touchscreen"));
    getWindow().setStatusBarColor(BG);
    getWindow().setNavigationBarColor(BG);
    SharedPreferences settings = getSharedPreferences("settings", 0);
    profile = settings.getString("profile", "Principal");
    prefs = getSharedPreferences("viewer_" + Uri.encode(profile), 0);
    FrameLayout root = new FrameLayout(this);
    root.setBackgroundColor(BG);
    root.setOnApplyWindowInsetsListener(
        (v, i) -> {
          v.setPadding(
              i.getSystemWindowInsetLeft(),
              i.getSystemWindowInsetTop(),
              i.getSystemWindowInsetRight(),
              i.getSystemWindowInsetBottom());
          return i.consumeSystemWindowInsets();
        });
    scroll = new ScrollView(this);
    body = box(true);
    body.setPadding(dp(tv ? 28 : 10), dp(82), dp(tv ? 28 : 10), dp(24));
    scroll.addView(body);
    root.addView(scroll, -1, -1);
    LinearLayout header = box(false);
    nav = rail(header);
    navigation = new Glass(header, scroll, dp(34));
    header.setBackground(navigation);
    header.setElevation(dp(8));
    pad(header, 4, 3);
    FrameLayout.LayoutParams top =
        new FrameLayout.LayoutParams(-2, -2, Gravity.TOP | Gravity.CENTER_HORIZONTAL);
    top.setMargins(dp(8), dp(12), dp(8), 0);
    root.addView(header, top);
    header.post(navigation::refresh);
    scroll.setOnScrollChangeListener((v, x, y, ox, oy) -> navigation.refresh());
    setContentView(root);
    home("Início");
  }

  List<JSONObject> saved(String key) {
    try {
      return items(new JSONArray(prefs.getString(key, "[]")));
    } catch (Exception e) {
      return new ArrayList<>();
    }
  }

  void home(String tab) {
    generation++;
    section = tab;
    nav.removeAllViews();
    body.removeAllViews();
    scroll.scrollTo(0, 0);
    for (String name :
        new String[] {"Início", "Filmes", "Séries", "Minha lista", "Buscar", "Fontes", profile}) {
      Runnable go = () -> home(name);
      if (name.equals("Buscar")) go = this::search;
      if (name.equals("Fontes")) go = this::settings;
      boolean isProfile = nav.getChildCount() == 6;
      if (isProfile) go = this::profiles;
      TextView t = button(nav, name, go);
      if (isProfile) icon(t, R.drawable.user, "Perfil: " + profile);
      else if (name.equals("Buscar")) icon(t, R.drawable.search, name);
      else if (name.equals("Minha lista")) icon(t, R.drawable.bookmark, name);
      else if (name.equals("Fontes")) icon(t, R.drawable.more, "Fontes e configurações");
      else pad(t, wide() ? 14 : 8, 4);
      if (!isProfile && name.equals(tab)) t.requestFocus();
    }
    if (tab.equals("Minha lista")) {
      List<JSONObject> list = saved("favorites");
      if (list.isEmpty())
        body.addView(text("Adicione títulos à sua lista na tela de detalhes.", 16, DIM));
      else shelf("Minha lista", list);
      return;
    }
    if (tab.equals("Início") && !saved("recent").isEmpty()) shelf("Recentes", saved("recent"));
    if (prefs.getBoolean("cinemeta", true) && !tab.equals("Séries"))
      catalog("Filmes", "movie", "top", META, "");
    if (prefs.getBoolean("cinemeta", true) && !tab.equals("Filmes"))
      catalog("Séries", "series", "top", META, "");
    if (!prefs.getBoolean("cinemeta", true) && saved("addons").isEmpty())
      button(body, "Configurar fontes", this::settings);
    for (JSONObject addon : saved("addons")) {
      for (JSONObject cat : items(addon.optJSONArray("catalogs"))) {
        String type = cat.optString("type");
        boolean needsInput = false;
        for (JSONObject param : items(cat.optJSONArray("extra")))
          if (param.optBoolean("isRequired")) needsInput = true;
        if (needsInput) continue;
        if (tab.equals("Filmes") && !type.equals("movie")
            || tab.equals("Séries") && !type.equals("series")) continue;
        catalog(
            cat.optString("name", cat.optString("id")),
            type,
            cat.optString("id"),
            addon.optString("base"),
            "");
      }
    }
  }

  void search() {
    ask(
        "Buscar filmes e séries",
        "Título",
        q -> {
          generation++;
          body.removeAllViews();
          scroll.scrollTo(0, 0);
          section = "Busca";
          String extra = "/search=" + Uri.encode(q);
          if (prefs.getBoolean("cinemeta", true))
            for (String type : new String[] {"movie", "series"})
              catalog(type.equals("movie") ? "Filmes" : "Séries", type, "top", META, extra);
          for (JSONObject addon : saved("addons")) {
            for (JSONObject cat : items(addon.optJSONArray("catalogs"))) {
              if (cat.optString("extra").contains("\"search\"")
                  || cat.optString("extraSupported").contains("\"search\""))
                catalog(
                    cat.optString("name", cat.optString("id")),
                    cat.optString("type"),
                    cat.optString("id"),
                    addon.optString("base"),
                    extra);
            }
          }
          if (body.getChildCount() == 0)
            body.addView(text("Nenhum catálogo com busca habilitada.", 16, DIM));
        });
  }

  void catalog(String title, String type, String id, String base, String extra) {
    LinearLayout holder = box(true);
    body.addView(holder, -1, -2);
    TextView msg = text(title + "  ·  Carregando…", 16, DIM);
    holder.addView(msg);
    fetch(
        () ->
            items(
                json(base + "/catalog/" + path(type, id) + extra + ".json").optJSONArray("metas")),
        list -> {
          if (list.isEmpty()) {
            msg.setText(title + "  ·  Nenhum resultado");
            return;
          }
          holder.removeAllViews();
          render(holder, title, list, base);
        },
        () -> msg.setText(title + "  ·  Catálogo indisponível"));
  }

  void shelf(String title, List<JSONObject> list) {
    render(body, title, list, META);
  }

  void render(LinearLayout parent, String title, List<JSONObject> list, String base) {
    parent.addView(text(title, 19, INK));
    LinearLayout row = rail(parent);
    for (JSONObject item : list) {
      String origin = parent == body ? item.optString("_origin", base) : base;
      boolean wide = item.optString("posterShape").equals("landscape");
      int width = wide ? 232 : 122;
      LinearLayout card = box(true);
      action(card, () -> details(item, origin), 0x00000000, 14);
      pad(card, 5, 5);
      String url = item.optString("poster", item.optString("background"));
      ImageView img =
          new ImageView(this) {
            @Override
            protected void onDraw(Canvas canvas) {
              super.onDraw(canvas);
              if (getTag() == null && !art.isShutdown()) Main.this.picture(this, url);
            }
          };
      img.setBackground(shape(0x22ffffff, 10));
      img.setClipToOutline(true);
      img.setScaleType(ImageView.ScaleType.CENTER_CROP);
      card.addView(img, dp(width), dp(wide ? 131 : 176));
      TextView label = text(item.optString("name"), 14, INK);
      label.setMaxLines(1);
      label.setEllipsize(android.text.TextUtils.TruncateAt.END);
      card.addView(label, dp(width), -2);
      String rating = item.optString("imdbRating"),
          year = item.optString("releaseInfo", item.optString("year"));
      card.addView(text(year + (rating.isEmpty() ? "" : "   ★ " + rating), 12, DIM), dp(width), -2);
      row.addView(card);
    }
  }

  interface Input {
    void accept(String value);
  }

  void ask(String title, String hint, Input result) {
    EditText edit = new EditText(this);
    edit.setHint(hint);
    edit.setSingleLine();
    new AlertDialog.Builder(this)
        .setTitle(title)
        .setView(edit)
        .setNegativeButton("Cancelar", null)
        .setPositiveButton(
            "OK",
            (d, w) -> {
              String s = edit.getText().toString().trim();
              if (!s.isEmpty()) result.accept(s);
            })
        .show();
  }

  void profiles() {
    SharedPreferences s = getSharedPreferences("settings", 0);
    List<String> names =
        new ArrayList<>(s.getStringSet("profiles", Collections.singleton("Principal")));
    Collections.sort(names);
    names.add("+ Criar perfil");
    Input select =
        name -> {
          Set<String> set =
              new HashSet<>(s.getStringSet("profiles", Collections.singleton("Principal")));
          if (name.length() > 24) {
            notice("Use até 24 caracteres.");
            return;
          }
          set.add(name);
          s.edit().putStringSet("profiles", set).putString("profile", name).apply();
          recreate();
        };
    new AlertDialog.Builder(this)
        .setTitle("Perfis neste aparelho")
        .setItems(
            names.toArray(new String[0]),
            (d, i) -> {
              if (i == names.size() - 1) ask("Criar perfil", "Nome", select);
              else select.accept(names.get(i));
            })
        .show();
  }

  void preferences() {
    String[] keys = {"cinemeta", "resume", "history", "external"};
    boolean[] values = {true, true, true, false};
    for (int i = 0; i < keys.length; i++) values[i] = prefs.getBoolean(keys[i], values[i]);
    new AlertDialog.Builder(this)
        .setTitle("Configurações • " + profile)
        .setMultiChoiceItems(
            new String[] {
              "Catálogo Cinemeta", "Retomar vídeo", "Guardar recentes", "Usar player externo"
            },
            values,
            (d, i, value) -> values[i] = value)
        .setNegativeButton("Cancelar", null)
        .setPositiveButton(
            "Salvar",
            (d, x) -> {
              SharedPreferences.Editor changes = prefs.edit();
              for (int i = 0; i < keys.length; i++) changes.putBoolean(keys[i], values[i]);
              if (!values[2]) changes.remove("recent");
              changes.apply();
              home("Início");
            })
        .show();
  }

  void settings() {
    List<JSONObject> addons = saved("addons");
    List<String> labels =
        new ArrayList<>(
            Arrays.asList(
                "+ Instalar complemento",
                "Abrir link de vídeo",
                "Abrir arquivo do aparelho",
                "Configurações"));
    for (JSONObject a : addons) labels.add("Remover • " + a.optString("name"));
    new AlertDialog.Builder(this)
        .setTitle("Fontes de " + profile)
        .setItems(
            labels.toArray(new String[0]),
            (d, i) -> {
              if (i == 0)
                ask(
                    "Complemento Stremio",
                    "https://…/manifest.json",
                    s -> {
                      notice("Consultando manifesto…");
                      fetch(
                          () -> {
                            String url = base(s);
                            JSONObject obj = json(url + "/manifest.json");
                            return new JSONObject()
                                .put("base", url)
                                .put("name", obj.getString("name"))
                                .put("catalogs", obj.optJSONArray("catalogs"))
                                .put("resources", obj.optJSONArray("resources"));
                          },
                          a -> {
                            for (JSONObject old : addons)
                              if (old.optString("base").equals(a.optString("base"))) {
                                notice("Já instalado");
                                return;
                              }
                            new AlertDialog.Builder(this)
                                .setTitle(a.optString("name"))
                                .setMessage(
                                    "Instale apenas fontes confiáveis. O complemento recebe os"
                                        + " identificadores dos títulos consultados.")
                                .setPositiveButton(
                                    "Instalar",
                                    (b, x) -> {
                                      addons.add(a);
                                      saveAddons(addons);
                                    })
                                .setNegativeButton("Cancelar", null)
                                .show();
                          },
                          () -> notice("Não foi possível ler o manifesto."));
                    });
              else if (i == 1)
                ask(
                    "Reproduzir vídeo",
                    "https://…/video.mp4",
                    url -> {
                      if (web(url)) play(url, "Vídeo", url, null);
                      else notice("Use um link HTTP ou HTTPS.");
                    });
              else if (i == 2) {
                try {
                  startActivityForResult(
                      new Intent(Intent.ACTION_OPEN_DOCUMENT)
                          .setType("video/*")
                          .addCategory(Intent.CATEGORY_OPENABLE),
                      1);
                } catch (ActivityNotFoundException e) {
                  notice("Sem seletor de arquivos neste dispositivo.");
                }
              } else if (i == 3) preferences();
              else {
                new AlertDialog.Builder(this)
                    .setTitle(labels.get(i) + "?")
                    .setPositiveButton(
                        "Remover",
                        (b, x) -> {
                          addons.remove(i - 4);
                          saveAddons(addons);
                        })
                    .setNegativeButton("Cancelar", null)
                    .show();
              }
            })
        .show();
  }

  void saveAddons(List<JSONObject> list) {
    prefs.edit().putString("addons", new JSONArray(list).toString()).apply();
    home("Início");
  }

  @Override
  protected void onActivityResult(int request, int result, Intent data) {
    super.onActivityResult(request, result, data);
    if (request == 1 && result == RESULT_OK && data != null && data.getData() != null) {
      String uri = data.getData().toString();
      play(uri, "Vídeo local", uri, null);
    }
  }

  String identity(JSONObject item) {
    return path(item.optString("type"), item.optString("id"));
  }

  boolean contains(String key, JSONObject item) {
    for (JSONObject o : saved(key)) if (identity(o).equals(identity(item))) return true;
    return false;
  }

  void storeItem(String key, JSONObject item, String origin, boolean add) {
    List<JSONObject> list = saved(key);
    list.removeIf(o -> identity(o).equals(identity(item)));
    if (add)
      try {
        JSONObject copy = new JSONObject();
        for (String k :
            new String[] {
              "id",
              "type",
              "name",
              "poster",
              "posterShape",
              "year",
              "releaseInfo",
              "imdbRating",
              "background",
              "description"
            }) copy.put(k, item.opt(k));
        list.add(0, copy.put("_origin", origin));
      } catch (JSONException e) {
        return;
      }
    if (key.equals("recent") && list.size() > 30) list.remove(list.size() - 1);
    prefs.edit().putString(key, new JSONArray(list).toString()).apply();
  }

  Dialog panel() {
    Dialog d = new Dialog(this, android.R.style.Theme_Material_NoActionBar);
    d.getWindow().setBackgroundDrawable(new ColorDrawable(0xff161718));
    if (Build.VERSION.SDK_INT >= 31) {
      d.getWindow().addFlags(WindowManager.LayoutParams.FLAG_BLUR_BEHIND);
      WindowManager.LayoutParams p = d.getWindow().getAttributes();
      p.setBlurBehindRadius(32);
      d.getWindow().setAttributes(p);
    }
    return d;
  }

  void details(JSONObject item, String origin) {
    Dialog d = panel();
    FrameLayout scene = new FrameLayout(this);
    ImageView hero = new ImageView(this);
    hero.setScaleType(ImageView.ScaleType.CENTER_CROP);
    scene.addView(hero, -1, -1);
    View shade = new View(this);
    shade.setBackground(
        new GradientDrawable(
            GradientDrawable.Orientation.TOP_BOTTOM,
            new int[] {0x18000000, 0x940b0b0c, 0xfa101111}));
    scene.addView(shade, -1, -1);
    ScrollView page = new ScrollView(this);
    LinearLayout col = box(true);
    pad(col, tv ? 34 : 16, 24);
    page.addView(col);
    scene.addView(page, -1, -1);
    d.setContentView(scene);
    d.show();
    TextView loading = text("Carregando detalhes…", 16, DIM);
    col.addView(loading);
    fetch(
        () -> json(origin + "/meta/" + identity(item) + ".json").getJSONObject("meta"),
        meta -> showDetails(d, hero, col, item, origin, meta),
        () -> showDetails(d, hero, col, item, origin, item));
  }

  void showDetails(
      Dialog d, ImageView hero, LinearLayout col, JSONObject item, String origin, JSONObject meta) {
    if (!d.isShowing()) return;
    col.removeAllViews();
    String name = item.optString("name"), type = item.optString("type");
    String bg = meta.optString("background", item.optString("poster"));
    if (web(bg)) picture(hero, bg);
    View spacer = new View(this);
    col.addView(
        spacer,
        -1,
        web(bg) ? (int) (getResources().getDisplayMetrics().heightPixels * .37) : dp(12));
    JSONArray genres = meta.optJSONArray("genres");
    col.addView(text(name, 28, INK));
    if (genres != null) {
      List<String> tags = new ArrayList<>();
      for (int i = 0; i < genres.length(); i++) tags.add(genres.optString(i));
      col.addView(text(android.text.TextUtils.join("   •   ", tags), 14, INK));
    }
    col.addView(
        text(
            meta.optString("releaseInfo")
                + "   "
                + meta.optString("runtime")
                + "   "
                + meta.optString("imdbRating"),
            14,
            LILAC));
    LinearLayout row = rail(col);
    List<JSONObject> episodes = items(meta.optJSONArray("videos"));
    if (!type.equals("series") || episodes.isEmpty())
      button(
              row,
              "▶  Assistir",
              () ->
                  sources((View) hero.getParent(), item, origin, item.optString("id"), name, meta))
          .requestFocus();
    String fav = "favorites";
    TextView toggle = button(row, "", () -> {});
    Runnable label =
        () ->
            icon(
                toggle,
                contains(fav, item) ? R.drawable.check : R.drawable.bookmark,
                contains(fav, item) ? "Remover da lista" : "Adicionar à lista");
    label.run();
    toggle.setOnClickListener(
        v -> {
          storeItem(fav, item, origin, !contains(fav, item));
          label.run();
        });
    button(row, "Voltar", d::dismiss);
    if (section.equals("Minha lista")) d.setOnDismissListener(x -> home(section));
    col.addView(text(meta.optString("description"), 15, DIM));
    JSONArray cast = meta.optJSONArray("cast");
    if (cast != null && cast.length() > 0) {
      col.addView(text("Elenco", 18, INK));
      LinearLayout people = rail(col);
      for (int i = 0; i < cast.length(); i++) people.addView(text(cast.optString(i), 14, DIM));
    }
    if (type.equals("series")) {
      if (episodes.isEmpty()) col.addView(text("Nenhum episódio disponível.", 15, DIM));
      Map<Integer, List<JSONObject>> seasons = new TreeMap<>();
      for (JSONObject e : episodes)
        seasons.computeIfAbsent(e.optInt("season", 1), k -> new ArrayList<>()).add(e);
      LinearLayout tabs = rail(col), rows = box(true);
      col.addView(rows);
      for (int season : seasons.keySet()) {
        Runnable list =
            () -> {
              rows.removeAllViews();
              for (JSONObject e : seasons.get(season)) {
                String title =
                    "T"
                        + season
                        + " E"
                        + e.optInt("episode")
                        + "   "
                        + e.optString("title", e.optString("name"));
                button(
                    rows,
                    title,
                    () ->
                        sources(
                            (View) hero.getParent(), item, origin, e.optString("id"), title, e));
              }
            };
        button(tabs, "Temporada " + season, list);
        if (rows.getChildCount() == 0) list.run();
      }
    }
  }

  void sources(
      View backdrop, JSONObject item, String origin, String id, String name, JSONObject meta) {
    Dialog d = panel();
    LinearLayout panel = box(true);
    Glass glass = new Glass(panel, backdrop, dp(20));
    panel.setBackground(glass);
    panel.addOnLayoutChangeListener((v, l, t, r, b, ol, ot, or, ob) -> glass.refresh());
    pad(panel, 8, 12);
    LinearLayout header = box(false);
    TextView title = text(name, 18, INK);
    title.setMaxLines(2);
    header.addView(title, new LinearLayout.LayoutParams(0, -2, 1));
    icon(button(header, "", d::dismiss), R.drawable.close, "Fechar");
    panel.addView(header);
    LinearLayout providers = rail(panel), filters = rail(panel);
    TextView status = text("Buscando fontes…", 14, DIM);
    panel.addView(status);
    ListView rows = new ListView(this);
    rows.setDivider(new ColorDrawable(Color.TRANSPARENT));
    rows.setDividerHeight(dp(4));
    rows.setSelector(new ColorDrawable(Color.TRANSPARENT));
    panel.addView(rows, new LinearLayout.LayoutParams(-1, 0, 1));
    TextView setup =
        button(
            panel,
            "Configurar fontes",
            () -> {
              d.dismiss();
              settings();
            });
    setup.setVisibility(View.GONE);
    d.setContentView(panel);
    d.show();
    Window window = d.getWindow();
    window.setBackgroundDrawable(new ColorDrawable(Color.TRANSPARENT));
    pickerDialog = d;
    d.setOnDismissListener(
        x -> {
          pickerDialog = null;
          if (section.equals("Início") && prefs.getBoolean("history", true)) home(section);
        });
    layoutPicker();
    class Picker extends BaseAdapter {
      List<JSONObject> all = new ArrayList<>(), shown = new ArrayList<>();
      Set<String> active = new HashSet<>();
      String provider = "";
      int pending, failed;

      public int getCount() {
        return shown.size();
      }

      public JSONObject getItem(int pos) {
        return shown.get(pos);
      }

      public long getItemId(int pos) {
        return pos;
      }

      public View getView(int pos, View old, ViewGroup parent) {
        JSONObject stream = getItem(pos);
        LinearLayout card = old == null ? box(true) : (LinearLayout) old;
        card.removeAllViews();
        StateListDrawable bg = new StateListDrawable();
        for (int s : new int[] {android.R.attr.state_selected, android.R.attr.state_pressed}) {
          GradientDrawable g = shape(0x55ffffff, 12);
          g.setStroke(dp(1), INK);
          bg.addState(new int[] {s}, g);
        }
        bg.addState(new int[] {}, shape(0x1cffffff, 12));
        card.setBackground(bg);
        pad(card, 8, 6);
        String raw = label(stream);
        String[] lines = raw.split("\\n", 2);
        String heading = stream.optString("name").trim();
        String sub = stream.optString("title", stream.optString("description"));
        if (!heading.isEmpty()) lines = new String[] {heading, sub};
        TextView top =
            text("▶  " + (lines[0].isEmpty() ? stream.optString("_source") : lines[0]), 16, INK);
        top.setTypeface(Typeface.DEFAULT_BOLD);
        card.addView(top);
        String tech = stream.optString("_source");
        for (String field : new String[] {"resolution", "source", "video", "hdr", "audio"}) {
          String tag = badge(stream, field);
          if (!tag.isEmpty()) tech += "   •   " + tag.toUpperCase(Locale.ROOT);
        }
        if (badge(stream, "atmos").equals("true")) tech += "   •   Atmos";
        JSONObject badges = stream.optJSONObject("_badges");
        if (badges != null && badges.optLong("size") > 0)
          tech += String.format(Locale.ROOT, "   %.2f GB", badges.optLong("size") / 1073741824.0);
        if (!badge(stream, "seeds").isEmpty()) tech += "   " + badge(stream, "seeds") + " seeds";
        TextView info = text(tech, 13, INK);
        Drawable audio = getDrawable(R.drawable.audio);
        audio.setBounds(0, 0, dp(16), dp(16));
        info.setCompoundDrawables(audio, null, null, null);
        info.setCompoundDrawablePadding(dp(5));
        card.addView(info);
        if (lines.length > 1 && !lines[1].isEmpty()) card.addView(text(lines[1], 12, DIM));
        return card;
      }

      boolean matches(JSONObject stream) {
        String raw = label(stream).toLowerCase(Locale.ROOT);
        if (!provider.isEmpty() && !provider.equals(stream.optString("_source"))) return false;
        if (active.contains("Instantâneas") && !badge(stream, "cached").equals("true"))
          return false;
        if (active.contains("Só MP4")
            && !badge(stream, "container").equals("mp4")
            && !raw.contains("mp4")
            && !stream.optString("url").toLowerCase(Locale.ROOT).contains(".mp4")) return false;
        if (active.contains("Áudio PT")
            && !raw.matches("(?s).*(pt-br|ptbr|portugu|dublado|🇧🇷).*")) return false;
        if (active.contains("HDR") && badge(stream, "hdr").isEmpty() && !raw.contains("hdr"))
          return false;
        return !(active.contains("4K") || active.contains("1080p") || active.contains("720p"))
            || active.contains(quality(stream));
      }

      void update() {
        setup.setVisibility(all.isEmpty() && pending == 0 ? View.VISIBLE : View.GONE);
        shown.clear();
        for (JSONObject s : all) if (matches(s)) shown.add(s);
        notifyDataSetChanged();
        if (all.isEmpty() && pending == 0) {
          status.setText(
              failed > 0
                  ? "Não foi possível consultar as fontes."
                  : "Sem links diretos. Instale um complemento que forneça vídeo por HTTP ou"
                        + " HTTPS.");
          return;
        }
        status.setText(
            shown.size()
                + " de "
                + all.size()
                + " fontes diretas"
                + (pending > 0 ? "  ·  Buscando…" : failed > 0 ? "  ·  Falhas: " + failed : ""));
      }

      void add(List<JSONObject> list, String source) {
        int count = 0;
        for (JSONObject s : list) {
          if (!web(s.optString("url"))) continue;
          try {
            s.put("_source", source);
          } catch (JSONException e) {
            continue;
          }
          all.add(s);
          count++;
        }
        if (count > 0)
          button(
              providers,
              source + " " + count,
              () -> {
                provider = source;
                update();
              });
        update();
      }
    }
    Picker picker = new Picker();
    rows.setAdapter(picker);
    button(
        providers,
        "Todas",
        () -> {
          picker.provider = "";
          picker.update();
        });
    for (String filter :
        new String[] {"Só MP4", "Instantâneas", "Áudio PT", "4K", "1080p", "HDR", "720p"}) {
      TextView chip = button(filters, filter, () -> {});
      chip.setOnClickListener(
          v -> {
            if (!picker.active.add(filter)) picker.active.remove(filter);
            chip.setText((picker.active.contains(filter) ? "✓ " : "") + filter);
            picker.update();
          });
    }
    rows.setOnItemClickListener(
        (p, v, pos, key) -> {
          JSONObject stream = picker.getItem(pos);
          if (prefs.getBoolean("history", true)) storeItem("recent", item, origin, true);
          play(stream.optString("url"), name, path(item.optString("type"), id), stream);
        });
    picker.add(classify(meta.optJSONArray("streams")), "Direto");
    for (JSONObject a : saved("addons")) {
      JSONArray resources = a.optJSONArray("resources");
      if (resources != null && !resources.toString().contains("\"stream\"")) continue;
      picker.pending++;
      fetch(
          () ->
              classify(
                  json(a.optString("base")
                          + "/stream/"
                          + path(item.optString("type"), id)
                          + ".json")
                      .optJSONArray("streams")),
          list -> {
            picker.pending--;
            picker.add(list, a.optString("name"));
          },
          () -> {
            picker.pending--;
            picker.failed++;
            picker.update();
          });
    }
    picker.update();
  }

  boolean wide() {
    return getResources().getConfiguration().orientation == Configuration.ORIENTATION_LANDSCAPE;
  }

  void tracks(int type) {
    if (!prepared || media == null) return;
    MediaPlayer m = media;
    List<String> names = new ArrayList<>();
    List<Integer> ids = new ArrayList<>();
    if (type != 2) {
      names.add("Desativar");
      ids.add(-1);
    }
    try {
      MediaPlayer.TrackInfo[] info = m.getTrackInfo();
      for (int i = 0; i < info.length; i++) {
        int kind = info[i].getTrackType();
        if (kind == type || (type == 4 && kind == 3)) {
          names.add((i + 1) + "   " + info[i].getLanguage());
          ids.add(i);
        }
      }
    } catch (RuntimeException e) {
      notice("Faixas indisponíveis");
      return;
    }
    new AlertDialog.Builder(this)
        .setTitle(type == 2 ? "Áudio" : "Legendas")
        .setItems(
            names.toArray(new String[0]),
            (d, i) -> {
              if (m != media) return;
              try {
                if (ids.get(i) >= 0) m.selectTrack(ids.get(i));
                else
                  for (int kind : new int[] {3, 4}) {
                    int track = m.getSelectedTrack(kind);
                    if (track >= 0) m.deselectTrack(track);
                  }
              } catch (RuntimeException e) {
                notice("Faixa incompatível");
              }
            })
        .show();
  }

  void savePosition() {
    if (prefs.getBoolean("resume", true)
        && prepared
        && video != null
        && video.getCurrentPosition() > 0)
      prefs.edit().putInt(progress, video.getCurrentPosition()).apply();
  }

  boolean external(String url) {
    try {
      startActivity(
          new Intent(Intent.ACTION_VIEW)
              .setDataAndType(Uri.parse(url), "video/*")
              .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION));
      return true;
    } catch (RuntimeException e) {
      notice("Nenhum player externo disponível");
      return false;
    }
  }

  void play(String url, String title, String id, JSONObject stream) {
    if (prefs.getBoolean("external", false) && external(url)) return;
    if (player != null) return;
    Dialog d = panel();
    player = d;
    d.getWindow().setBackgroundDrawable(new ColorDrawable(Color.BLACK));
    d.getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
    progress = "time:" + Uri.encode(id);
    FrameLayout frame = new FrameLayout(this);
    video = new VideoView(this);
    frame.addView(video, new FrameLayout.LayoutParams(-1, -1, Gravity.CENTER));
    LinearLayout menu = box(false);
    menu.setBackgroundColor(0x99000000);
    button(menu, "‹ Voltar", d::dismiss);
    button(menu, "Áudio", () -> tracks(2));
    button(menu, "CC", () -> tracks(4));
    button(menu, "↗", () -> external(url));
    TextView loading = text("Carregando • " + title, 15, INK);
    frame.addView(loading, new FrameLayout.LayoutParams(-2, -2, Gravity.CENTER));
    frame.addView(menu, new FrameLayout.LayoutParams(-1, -2, Gravity.TOP));
    d.setContentView(frame);
    d.show();
    MediaController controls = new MediaController(this);
    controls.setAnchorView(video);
    video.setMediaController(controls);
    Runnable hide = () -> menu.setVisibility(View.GONE);
    Runnable reveal =
        () -> {
          menu.removeCallbacks(hide);
          menu.setVisibility(View.VISIBLE);
          menu.postDelayed(hide, 5000);
          controls.show(5000);
        };
    video.setOnTouchListener(
        (v, e) -> {
          if (e.getAction() == MotionEvent.ACTION_UP) {
            if (menu.getVisibility() == View.VISIBLE) {
              hide.run();
              controls.hide();
            } else reveal.run();
            v.performClick();
          }
          return true;
        });
    d.setOnKeyListener(
        (dialog, key, event) -> {
          if (event.getAction() != KeyEvent.ACTION_DOWN || !prepared) return false;
          if (key == KeyEvent.KEYCODE_DPAD_UP) {
            reveal.run();
            menu.getChildAt(0).requestFocus();
            return true;
          }
          if (menu.getVisibility() == View.VISIBLE && menu.hasFocus()) return false;
          if (key == KeyEvent.KEYCODE_DPAD_CENTER || key == KeyEvent.KEYCODE_ENTER) {
            if (video.isPlaying()) video.pause();
            else video.start();
            reveal.run();
            return true;
          }
          if (key == KeyEvent.KEYCODE_DPAD_RIGHT || key == KeyEvent.KEYCODE_DPAD_LEFT) {
            video.seekTo(
                Math.max(
                    0,
                    video.getCurrentPosition()
                        + (key == KeyEvent.KEYCODE_DPAD_RIGHT ? 10000 : -10000)));
            reveal.run();
            return true;
          }
          return false;
        });
    d.setOnDismissListener(
        x -> {
          menu.removeCallbacks(hide);
          controls.hide();
          savePosition();
          video.stopPlayback();
          video = null;
          media = null;
          prepared = false;
          player = null;
          resume = false;
        });
    video.setOnPreparedListener(
        m -> {
          if (player != d || !d.isShowing()) return;
          media = m;
          prepared = true;
          loading.setVisibility(View.GONE);
          int pos = prefs.getBoolean("resume", true) ? prefs.getInt(progress, 0) : 0;
          if (pos > 0 && pos < m.getDuration() - 3000) video.seekTo(pos);
          if (foreground && d.isShowing()) {
            video.start();
            reveal.run();
          } else resume = true;
        });
    video.setOnCompletionListener(
        m -> {
          prepared = false;
          prefs.edit().remove(progress).apply();
          d.dismiss();
        });
    video.setOnErrorListener(
        (m, what, extra) -> {
          prepared = false;
          loading.setVisibility(View.GONE);
          notice("O aparelho não reproduziu esta fonte. Tente outra ou use ↗.");
          menu.removeCallbacks(hide);
          menu.setVisibility(View.VISIBLE);
          return true;
        });
    Map<String, String> headers = new HashMap<>();
    if (stream != null) {
      JSONObject hints = stream.optJSONObject("behaviorHints");
      JSONObject proxy = hints == null ? null : hints.optJSONObject("proxyHeaders");
      JSONObject request = proxy == null ? null : proxy.optJSONObject("request");
      if (request != null)
        for (Iterator<String> it = request.keys(); it.hasNext(); ) {
          String key = it.next();
          if (key.equalsIgnoreCase("User-Agent")
              || key.equalsIgnoreCase("Referer")
              || key.equalsIgnoreCase("Origin")) headers.put(key, request.optString(key));
        }
    }
    try {
      video.setVideoURI(Uri.parse(url), headers);
      video.requestFocus();
    } catch (RuntimeException e) {
      notice("Endereço inválido");
      d.dismiss();
    }
  }

  @Override
  protected void onPause() {
    foreground = false;
    if (video != null) {
      resume = video.isPlaying();
      savePosition();
      video.pause();
    }
    super.onPause();
  }

  @Override
  protected void onResume() {
    super.onResume();
    foreground = true;
    if (resume && video != null) video.start();
    resume = false;
  }

  @Override
  public void onBackPressed() {
    if (!section.equals("Início")) home("Início");
    else super.onBackPressed();
  }

  @Override
  protected void onDestroy() {
    if (player != null) player.dismiss();
    generation++;
    io.shutdownNow();
    art.shutdownNow();
    super.onDestroy();
  }
}
