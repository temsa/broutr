package app.broutr.android;

import android.app.Activity;
import android.graphics.Typeface;
import android.os.Build;
import android.view.Gravity;
import android.view.View;
import android.view.WindowInsets;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

/** Native widgets: system theme, font scaling, accessibility and touch targets. */
abstract class Screen extends Activity {
    LinearLayout body;
    int dp(int value) { return Math.round(value * getResources().getDisplayMetrics().density); }
    TextView text(String value, int sp) {
        TextView view = new TextView(this);
        view.setText(value);
        view.setTextSize(sp);
        return view;
    }
    void layout(String title) {
        body = new LinearLayout(this);
        body.setOrientation(LinearLayout.VERTICAL);
        int pad = dp(16);
        body.setPadding(pad, pad, pad, pad);
        if (Build.VERSION.SDK_INT >= 35 && getApplicationInfo().targetSdkVersion >= 35) {
            body.setOnApplyWindowInsetsListener((view, insets) -> {
                android.graphics.Insets bars = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
                view.setPadding(pad + bars.left, pad + bars.top, pad + bars.right, pad + bars.bottom);
                return insets;
            });
        }
        setContentView(body);
        LinearLayout header = new LinearLayout(this);
        header.setGravity(Gravity.CENTER_VERTICAL);
        ImageView cow = new ImageView(this);
        cow.setImageResource(R.drawable.broutr);
        cow.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
        header.addView(cow, dp(44), dp(44));
        TextView heading = text(title, 24);
        heading.setPadding(dp(12), 0, 0, 0);
        heading.setTypeface(Typeface.DEFAULT, Typeface.BOLD);
        header.addView(heading);
        body.addView(header);
    }
}
