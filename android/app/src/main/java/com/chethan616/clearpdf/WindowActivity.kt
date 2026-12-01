package com.chethan616.clearpdf

/**
 * A second window (#152): a file opened beside the main window, in split screen or on a tablet's
 * desktop, from a file's menu (Open in new window). It is the whole app, as [MainActivity] is, with a
 * view model of its own, in a task of its own each time it opens (the main window is single task, so
 * it could never be opened twice). The file comes as a VIEW intent, as one from another app does, so
 * closing it closes the window.
 */
class WindowActivity : MainActivity()
