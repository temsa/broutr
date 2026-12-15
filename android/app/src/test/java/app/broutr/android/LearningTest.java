package app.broutr.android;

import static org.junit.Assert.*;
import static org.robolectric.Shadows.shadowOf;

import android.content.*;
import android.content.pm.ResolveInfo;
import android.content.pm.ServiceInfo;
import android.net.Uri;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.RuntimeEnvironment;
import org.robolectric.annotation.Config;

@RunWith(RobolectricTestRunner.class)
@Config(sdk = 35)
public class LearningTest {
    final Context ctx = RuntimeEnvironment.getApplication();
    final Learning learning = new Learning(ctx);
    final Browsers.Entry a = entry("app.a", true), b = entry("app.b", false);
    final List<Browsers.Entry> browsers = Arrays.asList(a, b);
    static Browsers.Entry entry(String pkg, boolean priv) {
        return new Browsers.Entry(new ComponentName(pkg, "Browser"), pkg, null, priv);
    }
    static WebLink link(String url) {
        return WebLink.from(new Intent(Intent.ACTION_VIEW, Uri.parse(url)));
    }
    final WebLink docs = link("https://user:pass@work.example/workspace/secret?token=hidden#frag");
    @Test
    public void optInPauseEraseAndPrivacy() {
        learning.record(docs, "app.a", true);
        assertEquals(0, learning.count());
        learning.recording(true);
        learning.record(docs, "app.a", true);
        assertNull(learning.hint(docs, browsers));
        learning.record(docs, "app.a", true);
        assertTrue(learning.hint(docs, browsers).priv);
        String saved = ctx.getSharedPreferences("choices", 0).getAll().toString();
        for (String secret :
            new String[] {"work.example", "workspace", "secret", "pass@", "token", "hidden", "frag"})
            assertFalse(saved.contains(secret));
        assertNull(learning.hint(docs, Collections.singletonList(entry("app.a", false))));
        assertNull(learning.hint(docs, Collections.singletonList(b)));
        learning.suggesting(false);
        assertNull(learning.hint(docs, browsers));
        learning.record(docs, "app.b", false);
        assertEquals(3, learning.count());
        learning.recording(false);
        learning.record(docs, "app.b", false);
        assertEquals(3, learning.count());
        learning.clear();
        assertTrue(ctx.getSharedPreferences("choices", 0).getAll().isEmpty());
    }
    @Test
    public void workspaceIsolationAndNoDocumentOwnerGuess() {
        learning.recording(true);
        for (int i = 0; i < 2; i++) learning.record(link("https://github.com/Test/repo"), "app.a", true);
        assertTrue(learning.hint(link("https://github.com/orgs/test/projects"), browsers).priv);
        assertNull(learning.hint(link("https://github.com/other/repo"), browsers));
        for (int i = 0; i < 2; i++)
            learning.record(link("https://docs.google.com/document/d/123"), "app.a", false);
        assertNull(learning.hint(link("https://docs.google.com/document/d/123"), browsers));
    }
    @Test
    public void recentCorrectionSuppressesSiteDefault() {
        learning.recording(true);
        for (int i = 0; i < 8; i++) learning.record(docs, "app.a", true);
        WebLink other = link("https://work.example:443/other");
        assertTrue(learning.hint(other, browsers).priv);
        learning.record(other, "app.b", false);
        assertNull(learning.hint(other, browsers));
        learning.record(other, "app.b", false);
        assertSame(b, learning.hint(other, browsers).browser);
        assertNull(learning.hint(link("http://work.example/other"), browsers));
    }
    @Test
    public void quickSwitchReplacesOneVoteAndPreservesBothRows() throws Exception {
        learning.recording(true);
        learning.recordAt(docs, "app.b", false, 100);
        learning.recordAt(link("https://other.example/"), "app.a", false, 110);
        learning.recordAt(docs, "app.a", true, 160);
        assertNull(learning.hint(docs, browsers)); // One confirmation, not two.
        learning.recordAt(docs, "app.a", true, 161);
        assertTrue(learning.hint(docs, browsers).priv);
        SharedPreferences store = ctx.getSharedPreferences("choices", 0);
        org.json.JSONArray rows = new org.json.JSONArray(store.getString("rows", "[]"));
        assertEquals(4, rows.length());
        assertEquals(rows.getJSONArray(0).getString(4), rows.getJSONArray(2).getString(5));
        assertEquals(60, rows.getJSONArray(2).getInt(6));
        assertEquals(5, rows.getJSONArray(3).length());
        assertFalse(store.getAll().toString().contains("workspace"));
    }
    @Test
    public void delayControlsEarlierWeightAndPrivateOnlyChangesCount() {
        learning.recording(true);
        for (int delay : new int[] {0, 60, 120, 180, 181, 299, 300, 301, -1}) {
            learning.clear();
            learning.recordAt(docs, "app.a", false, 100);
            learning.recordAt(docs, "app.a", true, 100 + delay);
            learning.recordAt(docs, "app.a", true, 101 + delay);
            assertEquals("delay=" + delay, delay >= 0 && delay <= 180, learning.hint(docs, browsers) != null);
        }
    }
    @Test
    public void queryAndFragmentDifferencesDoNotCorrectOtherLinks() {
        learning.recording(true);
        for (String suffix : new String[] {"?q=1", "#section", "/different"}) {
            learning.clear();
            learning.recordAt(link("https://work.example/workspace/secret" + suffix), "app.b", false, 1);
            learning.recordAt(link("https://work.example/workspace/secret"), "app.a", true, 2);
            learning.recordAt(link("https://work.example/workspace/secret"), "app.a", true, 3);
            assertNull(learning.hint(docs, browsers));
        }
    }
    @Test
    public void legacyRowsSurviveMultipleCorrectionsAndClearingErasesIndex() {
        learning.recording(true);
        learning.suggesting(false); // Same four-field format as 0.2.x.
        learning.recordAt(docs, "app.a", false, 1);
        learning.suggesting(true);
        learning.recordAt(docs, "app.b", false, 2);
        learning.recordAt(docs, "app.a", true, 3);
        learning.recordAt(docs, "app.a", false, 4);
        assertFalse(learning.hint(docs, browsers).priv);
        assertTrue(ctx.getSharedPreferences("choices", 0).contains("recent"));
        learning.clear();
        assertTrue(ctx.getSharedPreferences("choices", 0).getAll().isEmpty());
    }
    @Test
    public void privateIntentRequiresAdvertisedCapabilityAndPinsProvider() {
        String pkg = "app.privatebrowser";
        assertNull(PrivateTabs.create(ctx, pkg, docs));
        Intent query = new Intent(PrivateTabs.SERVICE).setPackage(pkg);
        ResolveInfo result = new ResolveInfo();
        result.serviceInfo = new ServiceInfo();
        result.serviceInfo.packageName = pkg;
        result.serviceInfo.name = "Tabs";
        result.serviceInfo.exported = true;
        result.filter = new IntentFilter(PrivateTabs.SERVICE);
        result.filter.addCategory(PrivateTabs.CATEGORY);
        shadowOf(ctx.getPackageManager()).addResolveInfoForIntent(query, result);
        Intent launch = PrivateTabs.create(ctx, pkg, docs);
        assertNotNull(launch);
        assertEquals(pkg, launch.getPackage());
        assertEquals(docs.uri, launch.getData());
        assertTrue(launch.hasExtra(PrivateTabs.SESSION));
        assertTrue(launch.getBooleanExtra(PrivateTabs.EPHEMERAL, false));
        assertNull(launch.getClipData());
        assertEquals(0, launch.getFlags());
        assertNull(PrivateTabs.create(ctx, "app.unsupported", docs));
    }
}
