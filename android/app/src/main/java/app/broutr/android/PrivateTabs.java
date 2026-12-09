package app.broutr.android;

import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.os.Bundle;

/** AndroidX Browser's public, backwards-compatible Custom Tabs intent protocol. */
final class PrivateTabs {
    static final String SERVICE = "android.support.customtabs.action.CustomTabsService";
    static final String CATEGORY = "androidx.browser.customtabs.category.EphemeralBrowsing";
    static final String EPHEMERAL = "androidx.browser.customtabs.extra.ENABLE_EPHEMERAL_BROWSING";
    static final String SESSION = "android.support.customtabs.extra.SESSION";

    static boolean supported(Context ctx, String pkg) {
        Intent query = new Intent(SERVICE).setPackage(pkg);
        for (ResolveInfo match :
            ctx.getPackageManager().queryIntentServices(query, PackageManager.GET_RESOLVED_FILTER)) {
            if (match.serviceInfo != null && match.serviceInfo.exported
                && pkg.equals(match.serviceInfo.packageName) && match.filter != null
                && match.filter.hasCategory(CATEGORY))
                return true;
        }
        return false;
    }

    static Intent create(Context ctx, String pkg, WebLink link) {
        if (!supported(ctx, pkg))
            return null; // Recheck, never downgrade to a plain VIEW.
        Bundle session = new Bundle();
        session.putBinder(SESSION, null); // Marks a sessionless Custom Tab, not a regular VIEW.
        return new Intent(Intent.ACTION_VIEW, link.uri)
            .setPackage(pkg)
            .addCategory(Intent.CATEGORY_BROWSABLE)
            .putExtras(session)
            .putExtra(EPHEMERAL, true);
    }
}
