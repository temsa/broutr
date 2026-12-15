package app.broutr.android;

import android.app.AlertDialog;
import android.app.role.RoleManager;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.os.Build;
import android.os.Bundle;
import android.provider.Settings;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;

public final class SetupActivity extends Screen {
    private TextView status;
    private Button defaults;
    private Learning learning;
    private TextView stats;
    private Button erase;
    private Switch suggestions;

    @Override
    public void onCreate(Bundle state) {
        super.onCreate(state);
        layout("Settings");
        learning = new Learning(this);
        ScrollView scroll = new ScrollView(this);
        body.addView(scroll);
        LinearLayout form = new LinearLayout(this);
        form.setOrientation(LinearLayout.VERTICAL);
        scroll.addView(form);
        form.addView(section("Local learning"));
        Switch record = toggle("Record confirmed choices", learning.records());
        form.addView(record);
        form.addView(text("Off by default. Includes private choices. Only this device stores the browser, "
                + "requested mode and keyed fingerprints — never the full URL. Reopening the same link "
                  + "elsewhere within five minutes can correct an earlier choice.",
            15));
        suggestions = toggle("Suggest browser and private mode", learning.suggests());
        form.addView(suggestions);
        form.addView(
            text("After two consistent choices, show a suggestion. You always decide whether to open.", 15));
        stats = text("", 15);
        form.addView(stats);
        erase = new Button(this);
        erase.setText("Clear choice history");
        form.addView(erase);
        erase.setOnClickListener(v
            -> new AlertDialog.Builder(this)
                .setTitle("Clear local choices?")
                .setMessage(
                    "Deletes all recorded choices and their fingerprint key. Your settings stay unchanged.")
                .setNegativeButton(android.R.string.cancel, null)
                .setPositiveButton("Clear",
                    (d, w) -> {
                        learning.clear();
                        refreshLearning();
                    })
                .show());
        record.setOnCheckedChangeListener((b, on) -> {
            learning.recording(on);
            refreshLearning();
        })
        ;
        suggestions.setOnCheckedChangeListener((b, on) -> learning.suggesting(on));
        form.addView(section("Private browsing"));
        form.addView(text("Use the private toggle before choosing a browser. Only browsers that advertise "
                + "isolated, ephemeral tabs can open a private request. This is not a switch for "
                + "the browser’s internal incognito profile.",
            15));
        form.addView(section("Default browser"));
        status = text("", 17);
        status.setPadding(0, dp(20), 0, dp(20));
        form.addView(status);
        defaults = new Button(this);
        defaults.setText("Choose default browser");
        defaults.setOnClickListener(v -> chooseDefault());
        form.addView(defaults);
        Button done = new Button(this);
        done.setText("Done");
        done.setOnClickListener(v -> finish());
        form.addView(done);
    }

    private Switch toggle(String label, boolean on) {
        Switch s = new Switch(this);
        s.setText(label);
        s.setMinHeight(dp(52));
        s.setChecked(on);
        return s;
    }
    private TextView section(String label) {
        TextView v = text(label, 20);
        v.setPadding(0, dp(20), 0, dp(6));
        return v;
    }
    private void refreshLearning() {
        int n = learning.count();
        stats.setText(n + " / " + Learning.LIMIT + " recent choices stored.");
        erase.setEnabled(n > 0);
        suggestions.setEnabled(learning.records());
    }
    @Override
    public void onResume() {
        super.onResume();
        refreshLearning();
        boolean held = false;
        if (Build.VERSION.SDK_INT >= 29) {
            RoleManager roles = getSystemService(RoleManager.class);
            held = roles != null && roles.isRoleHeld(RoleManager.ROLE_BROWSER);
        }
        status.setText((held ? "broutr is your default browser handler."
                             : "Set broutr as your default browser to choose where web links open.")
            + "\n\nYou can also share a single web link to broutr without changing defaults.");
        defaults.setEnabled(!held);
    }

    private void chooseDefault() {
        try {
            if (Build.VERSION.SDK_INT >= 29) {
                RoleManager roles = getSystemService(RoleManager.class);
                if (roles != null && roles.isRoleAvailable(RoleManager.ROLE_BROWSER)) {
                    startActivityForResult(roles.createRequestRoleIntent(RoleManager.ROLE_BROWSER), 1);
                    return;
                }
            }
            startActivity(new Intent(Settings.ACTION_MANAGE_DEFAULT_APPS_SETTINGS));
        } catch (ActivityNotFoundException | SecurityException e) {
            status.setText(
                "Open system settings, then Apps → Default apps → Browser app, and choose broutr.");
        }
    }
}
