package app.nuvio.nativeplayer;

import android.graphics.*;
import android.graphics.drawable.Drawable;
import android.view.View;

// Sample the content under the panel at low resolution. No dependency on
// compositor blur, which can be disabled on Android TV and battery saver.
final class Glass extends Drawable {
  final View target, backdrop;
  final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG | Paint.FILTER_BITMAP_FLAG);
  Bitmap sample;
  final float radius;

  Glass(View target, View backdrop, float radius) {
    this.target = target;
    this.backdrop = backdrop;
    this.radius = radius;
  }

  void refresh() {
    if (backdrop.getWidth() == 0 || target.getWidth() == 0) return;
    int[] a = new int[2], b = new int[2];
    backdrop.getLocationOnScreen(a);
    target.getLocationOnScreen(b);
    int w = Math.max(1, target.getWidth() / 12), h = Math.max(1, target.getHeight() / 12);
    Bitmap bitmap = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888);
    Canvas c = new Canvas(bitmap);
    c.drawColor(0xff202124);
    c.scale(w / (float) target.getWidth(), h / (float) target.getHeight());
    c.translate(a[0] - b[0], a[1] - b[1]);
    backdrop.draw(c);
    sample = bitmap;
    invalidateSelf();
  }

  @Override
  public void draw(Canvas c) {
    RectF frame = new RectF(getBounds());
    frame.inset(1, 1);
    Path clip = new Path();
    clip.addRoundRect(frame, radius, radius, Path.Direction.CW);
    c.save();
    c.clipPath(clip);
    paint.setShader(null);
    paint.setStyle(Paint.Style.FILL);
    paint.setColor(Color.WHITE);
    if (sample != null) c.drawBitmap(sample, null, frame, paint);
    c.drawColor(0x82222426);
    paint.setShader(
        new LinearGradient(
            0, 0, frame.width(), frame.height(), 0x36ffffff, 0x08ffffff, Shader.TileMode.CLAMP));
    c.drawRect(frame, paint);
    c.restore();
    paint.setStyle(Paint.Style.STROKE);
    paint.setStrokeWidth(2);
    paint.setShader(
        new LinearGradient(
            0, 0, 0, Math.max(1, frame.height()), 0x72ffffff, 0x19ffffff, Shader.TileMode.CLAMP));
    c.drawPath(clip, paint);
  }

  @Override
  public int getOpacity() {
    return PixelFormat.TRANSLUCENT;
  }

  @Override
  public void setColorFilter(ColorFilter f) {
    paint.setColorFilter(f);
  }

  @Override
  public void setAlpha(int a) {
    paint.setAlpha(a);
  }
}
