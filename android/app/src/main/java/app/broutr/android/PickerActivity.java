package app.broutr.android;

import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.graphics.Typeface;
import android.os.Bundle;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.widget.*;
import java.util.ArrayList;
import java.util.List;

public final class PickerActivity extends Screen {
    private WebLink link;
    private Learning learning;
    private TextView status;
    private ListView list;
    private CheckBox privateMode;
    private boolean opening, userMode;
    private int generation;
    private List<Browsers.Entry> entries = new ArrayList<>();
    private Learning.Hint hint;
    private final Rows rows = new Rows();

    @Override
    public void onCreate(Bundle state) {
        super.onCreate(state);
        layout("Open link in…");
        learning = new Learning(this);
        link = WebLink.from(getIntent());
        TextView origin = text(link == null ? "Share a single HTTP or HTTPS link." : link.origin, 16);
        origin.setPadding(0, dp(8), 0, dp(4));
        body.addView(origin);
        privateMode = new CheckBox(this);
        privateMode.setText("Open in a private tab");
        privateMode.setMinHeight(dp(48));
        if (state != null) {
            userMode = state.getBoolean("userMode");
            privateMode.setChecked(state.getBoolean("private"));
        }
        privateMode.setOnClickListener(v -> {
            userMode = true;
            refreshRows();
        });
        body.addView(privateMode);
        TextView title = text("Tap a browser to open", 18);
        title.setTypeface(Typeface.DEFAULT, Typeface.BOLD);
        body.addView(title);
        status = text("", 14);
        status.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        body.addView(status);
        list = new ListView(this);
        list.setAdapter(rows);
        list.setOnItemClickListener((parent, view, index, id) -> open(index));
        body.addView(list, new LinearLayout.LayoutParams(-1, 0, 1));
        LinearLayout actions = new LinearLayout(this);
        Button settings = new Button(this);
        settings.setText("Settings");
        settings.setOnClickListener(v -> startActivity(new Intent(this, SetupActivity.class)));
        actions.addView(settings);
        Button cancel = new Button(this);
        cancel.setText(android.R.string.cancel);
        cancel.setOnClickListener(v -> finish());
        actions.addView(cancel);
        body.addView(actions);
    }
    @Override
    protected void onSaveInstanceState(Bundle out) {
        super.onSaveInstanceState(out);
        out.putBoolean("userMode", userMode);
        out.putBoolean("private", privateMode.isChecked());
    }
    @Override
    public void onResume() {
        super.onResume();
        if (link != null)
            load();
        else
            privateMode.setEnabled(false);
    }
    private void load() {
        final int request = ++generation;
        list.setEnabled(false);
        new Thread(() -> {
            List<Browsers.Entry> found = Browsers.discover(this, link.uri.getScheme());
            runOnUiThread(() -> {
                if (isFinishing() || isDestroyed() || request != generation)
                    return;
                hint = learning.hint(link, found);
                if (hint != null) {
                    found.remove(hint.browser);
                    found.add(0, hint.browser);
                }
                entries = found;
                if (!userMode)
                    privateMode.setChecked(hint != null && hint.priv);
                list.setEnabled(true);
                refreshRows();
                if (!entries.isEmpty() && !list.isInTouchMode()) {
                    list.requestFocus();
                    list.setSelection(0);
                }
            });
        }, "broutr-discovery").start();
    }
    private void refreshRows() {
        boolean anyPrivate = false;
        for (Browsers.Entry b : entries) anyPrivate |= b.privateTabs;
        privateMode.setEnabled(anyPrivate || privateMode.isChecked());
        String note = hint == null ? "" : hint.reason;
        if (entries.isEmpty())
            note = "No other browser is available for this link.";
        else if (!anyPrivate)
            note += (note.isEmpty() ? "" : "\n") + "No installed browser advertises private tabs.";
        status.setText(note);
        status.setVisibility(note.isEmpty() ? View.GONE : View.VISIBLE);
        rows.notifyDataSetChanged();
    }
    private void open(int index) {
        if (opening || !list.isEnabled() || index < 0 || index >= entries.size() || !rows.isEnabled(index))
            return;
        Browsers.Entry b = entries.get(index);
        boolean priv = privateMode.isChecked();
        String pkg = b.component.getPackageName();
        Intent target = priv ? PrivateTabs.create(this, pkg, link) : Browsers.outgoing(link, b.component);
        if (target == null) {
            unavailable();
            return;
        }
        opening = true;
        try {
            startActivity(target);
        } catch (ActivityNotFoundException | SecurityException e) {
            opening = false;
            unavailable();
            return;
        }
        learning.record(link, pkg, priv);
        finish();
    }
    private void unavailable() {
        // Preserve the requested mode even if a learned private capability disappeared.
        userMode = true;
        Toast.makeText(this, "Browser unavailable in this mode. Nothing was opened.", Toast.LENGTH_LONG)
            .show();
        load();
    }
    @Override
    public boolean onKeyUp(int keyCode, KeyEvent event) {
        if (!event.isCtrlPressed() && !event.isAltPressed() && !event.isMetaPressed()) {
            int c = event.getUnicodeChar();
            if (c >= '1' && c <= '9') {
                open(c - '1');
                return true;
            }
            if (keyCode == KeyEvent.KEYCODE_P && privateMode.isEnabled()) {
                privateMode.performClick();
                return true;
            }
            if (keyCode == KeyEvent.KEYCODE_ESCAPE) {
                finish();
                return true;
            }
        }
        return super.onKeyUp(keyCode, event);
    }
    private final class Rows extends BaseAdapter {
        public int getCount() {
            return entries.size();
        }
        public Browsers.Entry getItem(int i) {
            return entries.get(i);
        }
        public long getItemId(int i) {
            return i;
        }
        public boolean areAllItemsEnabled() {
            return false;
        }
        public boolean isEnabled(int i) {
            return !privateMode.isChecked() || getItem(i).privateTabs;
        }
        public View getView(int i, View recycled, ViewGroup parent) {
            Browsers.Entry item = getItem(i);
            LinearLayout row = new LinearLayout(PickerActivity.this);
            row.setGravity(Gravity.CENTER_VERTICAL);
            row.setMinimumHeight(dp(64));
            row.setPadding(dp(6), dp(4), dp(6), dp(4));
            ImageView icon = new ImageView(PickerActivity.this);
            icon.setImageDrawable(item.icon);
            icon.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
            row.addView(icon, dp(36), dp(36));
            LinearLayout names = new LinearLayout(PickerActivity.this);
            names.setOrientation(LinearLayout.VERTICAL);
            names.setPadding(dp(12), 0, dp(4), 0);
            TextView label = text(item.label, 18);
            label.setTypeface(Typeface.DEFAULT, Typeface.BOLD);
            names.addView(label);
            names.addView(text(item.privateTabs ? "Private tabs available" : "Normal only", 14));
            row.addView(names, new LinearLayout.LayoutParams(0, -2, 1));
            if (hint != null && item == hint.browser && privateMode.isChecked() == hint.priv)
                row.addView(text("Suggested  ", 14));
            if (i < 9)
                row.addView(text(Integer.toString(i + 1), 16));
            row.setEnabled(isEnabled(i));
            row.setAlpha(isEnabled(i) ? 1f : 0.48f);
            return row;
        }
    }
}
