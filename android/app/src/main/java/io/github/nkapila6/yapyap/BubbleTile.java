package io.github.nkapila6.yapyap;

import android.app.PendingIntent;
import android.content.Intent;
import android.os.Build;
import android.provider.Settings;
import android.service.quicksettings.Tile;
import android.service.quicksettings.TileService;

/**
 * A quick settings tile for the floating bubble: tap to hide it everywhere or bring it back. When the bubble is not
 * turned on yet, the tap opens the accessibility settings where it is.
 */
public class BubbleTile extends TileService {
    @Override
    public void onStartListening() {
        update();
    }

    @Override
    public void onClick() {
        if (!YapBubble.on(this)) {
            Intent i = new Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            if (Build.VERSION.SDK_INT >= 34) {
                startActivityAndCollapse(PendingIntent.getActivity(this, 0, i, PendingIntent.FLAG_IMMUTABLE));
            } else {
                startActivityAndCollapse(i);
            }
            return;
        }
        Models.prefs(this).edit().putBoolean("bubble_hidden", !YapBubble.hidden(this)).apply();
        YapBubble.refresh();
        update();
    }

    private void update() {
        Tile t = getQsTile();
        if (t == null) return;
        boolean on = YapBubble.on(this);
        boolean showing = on && !YapBubble.hidden(this);
        t.setState(showing ? Tile.STATE_ACTIVE : Tile.STATE_INACTIVE);
        t.setLabel("yapyap bubble");
        if (Build.VERSION.SDK_INT >= 29) t.setSubtitle(!on ? "Turn on" : showing ? "Showing" : "Hidden");
        t.updateTile();
    }
}
