package com.chethan616.artefact.rustui;

import android.annotation.SuppressLint;
import android.app.PendingIntent;
import android.content.Intent;
import android.os.Build;
import android.service.quicksettings.Tile;
import android.service.quicksettings.TileService;

import com.chethan616.clearpdf.todo.QuickTodoActivity;

/**
 * Quick Settings ▸ To-do (the Kotlin app's tile): opens the Quick to-do panel over whatever is on
 * screen, the shade folding away as it does. On the lock screen the phone is unlocked first, so a
 * list never shows over the lock screen.
 */
public final class QuickTodoTile extends TileService {
    @Override
    public void onStartListening() {
        super.onStartListening();
        Tile t = getQsTile();
        if (t != null) {
            t.setState(Tile.STATE_INACTIVE);
            t.updateTile();
        }
    }

    @Override
    public void onClick() {
        super.onClick();
        if (isLocked()) {
            unlockAndRun(this::open);
        } else {
            open();
        }
    }

    @SuppressLint("StartActivityAndCollapseDeprecated")
    @SuppressWarnings("deprecation")
    private void open() {
        // Explicit, and immutable: nothing another app holds can redirect or fill it in.
        Intent open = new Intent(this, QuickTodoActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        if (Build.VERSION.SDK_INT >= 34) {
            startActivityAndCollapse(PendingIntent.getActivity(this, 0, open,
                    PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT));
        } else {
            startActivityAndCollapse(open);
        }
    }
}
