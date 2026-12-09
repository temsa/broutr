package app.broutr.android;

import android.content.Intent;
import android.net.Uri;
import android.os.BadParcelableException;

import java.net.IDN;
import java.net.URI;
import java.net.URISyntaxException;
import java.util.Locale;

/** Validate the entire input before showing a destination or launching an app. */
final class WebLink {
    final Uri uri;
    final String origin;

    private WebLink(Uri uri, String origin) {
        this.uri = uri;
        this.origin = origin;
    }

    static WebLink from(Intent intent) {
        if (intent == null) return null;
        String value;
        if (Intent.ACTION_VIEW.equals(intent.getAction())) {
            value = intent.getDataString();
        } else if (Intent.ACTION_SEND.equals(intent.getAction()) && "text/plain".equals(intent.getType())) {
            try {
                CharSequence text = intent.getCharSequenceExtra(Intent.EXTRA_TEXT);
                value = text == null ? null : text.toString().trim();
            } catch (BadParcelableException | ClassCastException e) {
                return null;
            }
        } else return null;
        if (value == null || value.length() > 32768) return null;
        try {
            URI parsed = new URI(value);
            String scheme = parsed.getScheme();
            if (!("http".equalsIgnoreCase(scheme) || "https".equalsIgnoreCase(scheme))) return null;
            scheme = scheme.toLowerCase(Locale.ROOT);
            String authority = parsed.getRawAuthority();
            if (authority == null || authority.indexOf('@') != authority.lastIndexOf('@')) return null;
            String server = authority.substring(authority.lastIndexOf('@') + 1);
            // Show the ASCII representation of internationalized names. Never
            // include credentials, path, query, or fragment in the preview.
            if (!server.startsWith("[")) {
                int colon = server.lastIndexOf(':');
                String name = colon < 0 ? server : server.substring(0, colon);
                if (name.isEmpty() || name.contains("%")) return null;
                server = IDN.toASCII(name, IDN.USE_STD3_ASCII_RULES) + (colon < 0 ? "" : server.substring(colon));
            }
            URI display = new URI(scheme + "://" + server).parseServerAuthority();
            if (display.getHost() == null || display.getPort() > 65535 || server.endsWith(":")) return null;
            return new WebLink(Uri.parse(value).normalizeScheme(), display.toASCIIString());
        } catch (URISyntaxException | IllegalArgumentException e) {
            return null;
        }
    }
}
