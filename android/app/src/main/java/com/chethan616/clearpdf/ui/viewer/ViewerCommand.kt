package com.chethan616.clearpdf.ui.viewer

import android.view.KeyEvent.*

/** Commands left over after Android and focused text fields have handled their keys. */
internal enum class ViewerCommand {
    Copy, SelectPage, Undo, Redo, Find, Open, Save, SaveCopy, Delete, Escape, Next, Previous,
}

internal fun viewerCommand(key: Int, ctrl: Boolean, shift: Boolean): ViewerCommand? = when {
    ctrl && shift -> when (key) {
        KEYCODE_Z -> ViewerCommand.Redo
        KEYCODE_S -> ViewerCommand.SaveCopy
        else -> null
    }
    ctrl -> when (key) {
        KEYCODE_C -> ViewerCommand.Copy
        KEYCODE_A -> ViewerCommand.SelectPage
        KEYCODE_Z -> ViewerCommand.Undo
        KEYCODE_Y -> ViewerCommand.Redo
        KEYCODE_F -> ViewerCommand.Find
        KEYCODE_O -> ViewerCommand.Open
        KEYCODE_S -> ViewerCommand.Save
        else -> null
    }
    key == KEYCODE_SPACE -> if (shift) ViewerCommand.Previous else ViewerCommand.Next
    shift -> null
    key == KEYCODE_ESCAPE -> ViewerCommand.Escape
    key == KEYCODE_FORWARD_DEL -> ViewerCommand.Delete
    else -> null
}
