package app.broutr.android;

import android.content.Context;
import android.content.SharedPreferences;
import android.net.Uri;
import android.util.Base64;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.SecureRandom;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.UUID;
import javax.crypto.Mac;
import javax.crypto.spec.SecretKeySpec;
import org.json.JSONArray;
import org.json.JSONException;

/** Opt-in, bounded history. Opaque keys never contain raw sites, paths or query strings. */
final class Learning {
    static final int LIMIT = 512;
    private static final int EXPIRE = 300, FULL = EXPIRE - 60, MAX_RECENT = 64;
    private static final int EVENT = 4, CORRECTS = 5, DELAY = 6;
    private final SharedPreferences settings, data;
    Learning(Context ctx) {
        settings = ctx.getSharedPreferences("preferences", Context.MODE_PRIVATE);
        data = ctx.getSharedPreferences("choices", Context.MODE_PRIVATE);
    }
    boolean records() {
        return settings.getBoolean("record", false);
    }
    boolean suggests() {
        return settings.getBoolean("suggest", true);
    }
    void recording(boolean on) {
        settings.edit().putBoolean("record", on).apply();
    }
    void suggesting(boolean on) {
        settings.edit().putBoolean("suggest", on).apply();
    }
    void clear() {
        data.edit().clear().apply();
    }
    private JSONArray rows() {
        return array("rows");
    }
    private JSONArray array(String name) {
        try {
            return new JSONArray(data.getString(name, "[]"));
        } catch (JSONException e) {
            return new JSONArray();
        }
    }
    int count() {
        return rows().length();
    }
    private static String hash(byte[] key, String scope) throws GeneralSecurityException {
        Mac mac = Mac.getInstance("HmacSHA256");
        mac.init(new SecretKeySpec(key, "HmacSHA256"));
        return Base64.encodeToString(mac.doFinal(scope.getBytes(StandardCharsets.UTF_8)), Base64.NO_WRAP);
    }
    static final class Scope {
        final String site, path;
        Scope(WebLink link, byte[] key) throws GeneralSecurityException {
            Uri origin = Uri.parse(link.origin);
            String host = origin.getHost().toLowerCase(Locale.ROOT);
            int port = origin.getPort();
            String siteId = origin.getScheme() + "://" + host + ":"
                + (port == -1 ? ("https".equals(origin.getScheme()) ? 443 : 80) : port);
            String pathValue = link.uri.getEncodedPath();
            String[] parts = (pathValue == null ? "" : pathValue).split("/", -1);
            String prefix = parts.length > 1 ? parts[1] : "";
            String second = parts.length > 2 ? parts[2] : "";
            boolean shared = true;
            switch (host) {
                case "github.com":
                    if (Arrays.asList("orgs", "users").contains(prefix))
                        prefix = second;
                    else if (Arrays
                                 .asList("login", "settings", "dashboard", "notifications", "issues", "pulls",
                                     "search", "explore", "marketplace")
                                 .contains(prefix))
                        prefix = "";
                    prefix = prefix.toLowerCase(Locale.ROOT);
                    break;
                case "gitlab.com":
                    if (prefix.equals("groups"))
                        prefix = second;
                    else if (Arrays.asList("-", "users", "dashboard", "explore", "admin", "search")
                                 .contains(prefix))
                        prefix = "";
                    break;
                case "bitbucket.org":
                    if (prefix.equals("workspaces"))
                        prefix = second;
                    else if (Arrays.asList("account", "dashboard", "site", "!api").contains(prefix))
                        prefix = "";
                    break;
                case "dev.azure.com":
                    prefix = prefix.toLowerCase(Locale.ROOT);
                    break;
                case "app.slack.com":
                    prefix = prefix.equals("client") ? second : "";
                    break;
                case "docs.google.com":
                case "drive.google.com":
                case "teams.microsoft.com":
                case "onedrive.live.com":
                    prefix = "";
                    break;
                default:
                    shared = false;
            }
            site = shared ? "" : hash(key, "site\0" + siteId);
            path = prefix.isEmpty() ? "" : hash(key, "path\0" + siteId + "\0" + prefix);
        }
    }
    // Exact-link HMACs live only in this bounded index, not in the dataset.
    // Each index item contains [fingerprint, time, event id, package, private].
    private void track(SharedPreferences.Editor edit, JSONArray row, String fingerprint, long now) {
        JSONArray old = array("recent"), recent = new JSONArray();
        String id = UUID.randomUUID().toString();
        row.put(id);
        for (int i = 0; i < old.length(); i++) {
            JSONArray item = old.optJSONArray(i);
            if (item == null || item.length() != 5)
                continue;
            long time = item.optLong(1, -1);
            if (time < 0 || time > now || now - time >= EXPIRE)
                continue;
            if (!fingerprint.equals(item.optString(0)))
                recent.put(item);
            else if (!row.optString(2).equals(item.optString(3)) || row.optBoolean(3) != item.optBoolean(4))
                row.put(item.optString(2)).put(now - time);
        }
        while (recent.length() >= MAX_RECENT) recent.remove(0);
        recent.put(
            new JSONArray().put(fingerprint).put(now).put(id).put(row.optString(2)).put(row.optBoolean(3)));
        edit.putString("recent", recent.toString());
    }

    // Row: [site key, path key, package, private, optional event id, corrected id, delay].
    void record(WebLink link, String pkg, boolean priv) {
        recordAt(link, pkg, priv, System.currentTimeMillis() / 1000);
    }
    void recordAt(WebLink link, String pkg, boolean priv, long now) {
        if (!records())
            return;
        try {
            SharedPreferences.Editor edit = data.edit();
            String encoded = data.getString("key", null);
            byte[] key;
            if (encoded == null) {
                key = new byte[32];
                new SecureRandom().nextBytes(key);
                edit.putString("key", Base64.encodeToString(key, Base64.NO_WRAP));
            } else
                key = Base64.decode(encoded, Base64.NO_WRAP);
            Scope scope = new Scope(link, key);
            JSONArray rows = rows();
            while (rows.length() >= LIMIT) rows.remove(0);
            JSONArray row =
                new JSONArray().put(scope.site).put(suggests() ? scope.path : "").put(pkg).put(priv);
            if (suggests())
                track(edit, row, hash(key, "retry\0" + link.uri.toString()), now);
            rows.put(row);
            edit.putString("rows", rows.toString()).apply();
        } catch (GeneralSecurityException
            | IllegalArgumentException ignored) { /* recording must not block opening */
        }
    }
    static final class Hint {
        final Browsers.Entry browser;
        final boolean priv;
        final String reason;
        Hint(Browsers.Entry b, boolean p, String r) {
            browser = b;
            priv = p;
            reason = r;
        }
    }
    Hint hint(WebLink link, List<Browsers.Entry> browsers) {
        if (!records() || !suggests() || !data.contains("key"))
            return null;
        try {
            Scope scope = new Scope(link, Base64.decode(data.getString("key", ""), Base64.NO_WRAP));
            JSONArray rows = rows();
            Map<String, Integer> weights = new HashMap<>();
            List<JSONArray> path = new ArrayList<>(), site = new ArrayList<>();
            for (int i = rows.length() - 1; i >= 0 && (path.size() < 8 || site.size() < 8); i--) {
                JSONArray row = rows.optJSONArray(i);
                if (row == null || row.length() < 4)
                    continue;
                // Visit newest first so an immediate retry removes the earlier vote
                // before it can consume one of the eight slots. Follow chains too.
                int delay = row.optInt(DELAY, -1);
                if (delay >= 0 && delay < EXPIRE && !row.optString(CORRECTS).isEmpty())
                    weights.put(row.optString(CORRECTS), Math.max(0, delay - 60));
                if (weights.getOrDefault(row.optString(EVENT), FULL) == 0)
                    continue;
                if (path.size() < 8 && !scope.path.isEmpty() && scope.path.equals(row.optString(1)))
                    path.add(row);
                if (site.size() < 8 && !scope.site.isEmpty() && scope.site.equals(row.optString(0)))
                    site.add(row);
            }
            for (List<JSONArray> bucket : Arrays.asList(path, site)) {
                if (bucket.size() < 2)
                    continue;
                JSONArray latest = bucket.get(0);
                int hits = 0, support = 0, total = 0;
                for (JSONArray row : bucket) {
                    int weight = weights.getOrDefault(row.optString(EVENT), FULL);
                    total += weight;
                    if (same(row, latest)) {
                        hits++;
                        support += weight;
                    }
                }
                if (hits < 2 || support * 5 < total * 4)
                    continue;
                if (bucket == site)
                    for (JSONArray row : path)
                        if (!same(row, latest))
                            return null;
                for (Browsers.Entry b : browsers)
                    if (b.component.getPackageName().equals(latest.optString(2))
                        && (!latest.optBoolean(3) || b.privateTabs))
                        return new Hint(b, latest.optBoolean(3),
                            "History: " + hits + "/" + bucket.size() + " recent choices for this "
                                + (bucket == path ? "path prefix" : "site")
                                + (total < bucket.size() * FULL ? " (retry weighted)." : "."));
                return null;
            }
        } catch (GeneralSecurityException | IllegalArgumentException ignored) {
        }
        return null;
    }
    private static boolean same(JSONArray a, JSONArray b) {
        return a.optString(2).equals(b.optString(2)) && a.optBoolean(3) == b.optBoolean(3);
    }
}
