package app.broutr.android;

import android.content.*;
import android.content.pm.*;
import android.net.Uri;

import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.RuntimeEnvironment;
import org.robolectric.annotation.Config;

import static org.junit.Assert.*;

@RunWith(RobolectricTestRunner.class)
@Config(sdk = 35)
public class RoutingTest {
    private static Intent view(String url) { return new Intent(Intent.ACTION_VIEW, Uri.parse(url)); }
    private final Context app = RuntimeEnvironment.getApplication();

    @Test public void showsOnlyOriginAndPreservesEncodedLink() {
        String url = "https://me:secret@example.org:8080/a%2Fb?session=x#anchor";
        WebLink link = WebLink.from(view(url));
        assertEquals("https://example.org:8080", link.origin);
        assertEquals(url, link.uri.toString());
        assertEquals("https://xn--bcher-kva.example", WebLink.from(view("https://bücher.example/a")).origin);
        assertEquals("http://[::1]:8000", WebLink.from(view("http://[::1]:8000/a")).origin);
    }

    @Test public void rejectsUnsupportedOrAmbiguousInput() {
        for (String bad : new String[]{"intent://x#Intent;end", "javascript:void(0)", "file:///x", "content://x/key", "https:example.org", "https:///lost", "https://user@a@b", "https://good.com\\@bad.com", "https://example.org:65536", "https://a https://b"})
            assertNull(bad, WebLink.from(view(bad)));
        assertNull(WebLink.from(new Intent(Intent.ACTION_EDIT, Uri.parse("https://example.org"))));
        assertNull(WebLink.from(null));
    }

    @Test public void shareMustBeASinglePlainTextWebUrl() {
        Intent send = new Intent(Intent.ACTION_SEND).setType("text/plain");
        assertNull(WebLink.from(send));
        send.putExtra(Intent.EXTRA_TEXT, " https://example.org/x?a=1 ");
        assertEquals("https://example.org/x?a=1", WebLink.from(send).uri.toString());
        assertNull(WebLink.from(send.setType("text/html")));
        assertNull(WebLink.from(send.setType("text/plain").putExtra(Intent.EXTRA_TEXT, "Look: https://example.org")));
    }

    @Test public void handoffIsFreshAndExplicit() {
        Intent source = view("https://example.org/a?b=c#d").putExtra("arbitrary", "ignore")
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_ACTIVITY_NEW_TASK);
        source.setClipData(ClipData.newPlainText("ignored", "private"));
        ComponentName target = new ComponentName("test.browser", "test.browser.Open");
        Intent out = Browsers.outgoing(WebLink.from(source), target);
        assertEquals(Intent.ACTION_VIEW, out.getAction());
        assertEquals(source.getData(), out.getData());
        assertEquals(target, out.getComponent());
        assertTrue(out.hasCategory(Intent.CATEGORY_BROWSABLE));
        assertNull(out.getExtras()); assertNull(out.getClipData()); assertNull(out.getSelector());
        assertEquals(0, out.getFlags());
    }

    @Test public void acceptsOnlyOtherAccessibleGeneralWebHandlers() throws Exception {
        ResolveInfo result = new ResolveInfo();
        result.activityInfo = new ActivityInfo();
        result.activityInfo.exported = true;
        result.activityInfo.packageName = "test.browser";
        result.filter = new IntentFilter(Intent.ACTION_VIEW);
        result.filter.addCategory(Intent.CATEGORY_BROWSABLE); result.filter.addDataScheme("https");
        assertTrue(Browsers.eligible(app, result, "https"));
        assertFalse(Browsers.eligible(app, result, "http"));
        result.activityInfo.packageName = app.getPackageName();
        assertFalse(Browsers.eligible(app, result, "https"));
        result.activityInfo.packageName = "test.browser"; result.activityInfo.exported = false;
        assertFalse(Browsers.eligible(app, result, "https"));
        result.activityInfo.exported = true; result.filter.addDataAuthority("broutr.invalid", null);
        assertFalse(Browsers.eligible(app, result, "https"));
        result.filter.addDataAuthority("*", null);
        assertTrue(Browsers.eligible(app, result, "https"));
        result.filter.addDataPath("/only", 0);
        assertFalse(Browsers.eligible(app, result, "https"));
    }
}
