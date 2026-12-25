package com.chethan616.artefact.rustui;

/**
 * Quick to-do (the Kotlin app's QuickTodoActivity): the launcher shortcut and the Quick Settings tile
 * open the to-do panel in a translucent window over whatever app is in front. It runs the app in a
 * process of its own (the native library holds one window per process), started on the
 * {@code quicktodo} screen; the panel asks to be closed with the host command {@code quick_todo_close}.
 */
public class QuickTodoActivity extends ArtefactActivity {
    @Override
    protected boolean floating() {
        return true;
    }
}
