package app.broutr.android;

import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.ActivityInfo;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.graphics.drawable.Drawable;
import android.net.Uri;

import java.text.Collator;
import java.util.ArrayList;
import java.util.List;

final class Browsers {
    static final class Entry {
        final ComponentName component;
        final String label;
        final Drawable icon;
        final boolean privateTabs;
        Entry(ComponentName component, String label, Drawable icon, boolean privateTabs) {
            this.component = component;
            this.label = label;
            this.icon = icon;
            this.privateTabs = privateTabs;
        }
    }

    static boolean eligible(Context context, ResolveInfo result, String scheme) {
        ActivityInfo info = result.activityInfo;
        IntentFilter filter = result.filter;
        if (info == null || !info.exported || context.getPackageName().equals(info.packageName)
            || (info.permission != null && context.checkSelfPermission(info.permission) != PackageManager.PERMISSION_GRANTED)
            || filter == null || !filter.hasDataScheme(scheme) || !filter.hasCategory(Intent.CATEGORY_BROWSABLE)
            || filter.countDataPaths() != 0 || filter.countDataSchemeSpecificParts() != 0) return false;
        // A handler limited to one domain is an app link, not a general browser.
        if (filter.countDataAuthorities() == 0) return true;
        for (int i = 0; i < filter.countDataAuthorities(); i++) {
            IntentFilter.AuthorityEntry a = filter.getDataAuthority(i);
            if ("*".equals(a.getHost()) && a.getPort() == -1) return true;
        }
        return false;
    }

    static List<Entry> discover(Context context, String scheme) {
        PackageManager pm = context.getPackageManager();
        List<Entry> found = new ArrayList<>();
        Intent probe = new Intent(Intent.ACTION_VIEW, Uri.parse(scheme + "://broutr.invalid/"))
                .addCategory(Intent.CATEGORY_BROWSABLE);
        // Query visible packages individually: unscoped web resolution can be
        // restricted to the default browser (which can be broutr itself).
        for (ApplicationInfo app : pm.getInstalledApplications(0)) {
            if (context.getPackageName().equals(app.packageName)) continue;
            List<ResolveInfo> matches = pm.queryIntentActivities(probe.setPackage(app.packageName),
                    PackageManager.MATCH_DEFAULT_ONLY | PackageManager.GET_RESOLVED_FILTER);
            for (ResolveInfo match : matches) {
                if (!eligible(context, match, scheme)) continue;
                ComponentName component = new ComponentName(app.packageName, match.activityInfo.name);
                found.add(new Entry(component, app.loadLabel(pm).toString(), app.loadIcon(pm), PrivateTabs.supported(context, app.packageName)));
                break; // One row per browser app, not per alias/activity.
            }
        }
        Collator order = Collator.getInstance();
        found.sort((a, b) -> {
            int cmp = order.compare(a.label, b.label);
            return cmp != 0 ? cmp : a.component.compareTo(b.component);
        });
        return found;
    }

    static Intent outgoing(WebLink link, ComponentName destination) {
        // Do not clone the caller's intent, extras, selector, ClipData, URI
        // grants or task flags. Explicit targeting prevents a default-handler loop.
        return new Intent(Intent.ACTION_VIEW, link.uri).addCategory(Intent.CATEGORY_BROWSABLE)
                .setComponent(destination);
    }
}
