package app.nuvio.nativeplayer;

import android.net.Uri;
import java.io.*;
import java.net.*;
import java.util.*;
import org.json.*;

final class Api {
  static {
    System.loadLibrary("nuvio_android");
  }

  private static native String enrich(String streams);

  static List<JSONObject> classify(JSONArray streams) {
    if (streams == null) return new ArrayList<>();
    try {
      String enriched = enrich(streams.toString());
      if (enriched != null) return items(new JSONArray(enriched));
    } catch (JSONException ignored) {
    }
    return items(streams);
  }

  static String badge(JSONObject stream, String field) {
    JSONObject obj = stream.optJSONObject("_badges");
    if (obj == null || obj.isNull(field)) return "";
    return obj.optString(field);
  }

  static final String META = "https://v3-cinemeta.strem.io";

  static String base(String url) throws Exception {
    url =
        url.trim()
            .replaceFirst("^stremio://", "https://")
            .replaceFirst("/manifest\\.json/?$", "")
            .replaceFirst("/$", "");
    URL parsed = new URL(url);
    if (!web(url)
        || parsed.getHost().isEmpty()
        || parsed.getUserInfo() != null
        || parsed.getQuery() != null) throw new IOException();
    return url;
  }

  static boolean web(String s) {
    return s.startsWith("https://") || s.startsWith("http://");
  }

  static byte[] read(String url) throws IOException {
    if (!web(url)) throw new IOException();
    HttpURLConnection c = (HttpURLConnection) new URL(url).openConnection();
    c.setConnectTimeout(9000);
    c.setReadTimeout(18000);
    c.setRequestProperty("User-Agent", "NuvioNative/0.3.9 Android");
    try (InputStream in = c.getInputStream();
        ByteArrayOutputStream out = new ByteArrayOutputStream()) {
      byte[] buf = new byte[16384];
      int n;
      while ((n = in.read(buf)) != -1) {
        if (out.size() + n > 10 * 1024 * 1024) throw new IOException();
        out.write(buf, 0, n);
      }
      return out.toByteArray();
    } finally {
      c.disconnect();
    }
  }

  static JSONObject json(String url) throws Exception {
    return new JSONObject(new String(read(url), "UTF-8"));
  }

  static List<JSONObject> items(JSONArray array) {
    List<JSONObject> list = new ArrayList<>();
    if (array != null)
      for (int i = 0; i < array.length(); i++) {
        JSONObject o = array.optJSONObject(i);
        if (o != null) list.add(o);
      }
    return list;
  }

  static String path(String type, String id) {
    return Uri.encode(type) + "/" + Uri.encode(id, ":");
  }

  static String label(JSONObject stream) {
    return (stream.optString("name")
            + " "
            + stream.optString("title", stream.optString("description", "")))
        .trim();
  }

  static String quality(JSONObject stream) {
    String resolution = badge(stream, "resolution");
    if (!resolution.isEmpty()) return resolution;
    String s = label(stream).toLowerCase(Locale.ROOT);
    if (s.contains("2160") || s.contains("4k")) return "4K";
    if (s.contains("1080")) return "1080p";
    if (s.contains("720")) return "720p";
    return "Outras";
  }
}
