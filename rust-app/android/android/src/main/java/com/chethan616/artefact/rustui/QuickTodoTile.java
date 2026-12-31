package com.chethan616.artefact.rustui;

import android.annotation.SuppressLint;
import android.app.PendingIntent;
import android.content.Intent;
import android.os.Build;
import android.service.quicksettings.Tile;
import android.service.quicksettings.TileService;

import com.chethan616.clearpdf.todo.QuickTodoActivity;

/** Quick Settings ▸ Quick to-do: opens the app on the to-do list (the launcher shortcut's `todo`). */
public final class QuickTodoTile extends TileService {
    @Override
    public void onStartListening() {
        Tile t = getQsTile();
        if (t != null) {
            t.setState(Tile.STATE_INACTIVE);
            t.updateTile();
        }
    }

    @Override
    @SuppressLint("StartActivityAndCollapseDeprecated")
    @SuppressWarnings("deprecation")
    public void onClick() {
        Intent open = new Intent(this, QuickTodoActivity.class)
                .setAction("com.chethan616.artefact.QUICK_TODO")
                .putExtra(HostBridge.EXTRA_GO, "quicktodo")
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        if (Build.VERSION.SDK_INT >= 34) {
            startActivityAndCollapse(PendingIntent.getActivity(this, 0, open,
                    PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT));
        } else {
            startActivityAndCollapse(open);
        }
    }
}
