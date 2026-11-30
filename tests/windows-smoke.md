# Windows x64 smoke checklist

Run `mono-notepad.exe` from the **mono-notepad-windows-x64** artifact on Windows 10 and Windows 11. Record OS version, CI commit, display scales, and outcomes.

1. Check the executable and taskbar icon. Launch and type immediately. Confirm that the custom title bar appears without a console. Drag from empty chrome, resize all edges and corners, double-click to maximize and restore, and use each caption button. Verify that tabs and buttons never start window dragging.
2. Drag the window between monitors at different scaling factors, including a monitor positioned left of the primary one. Check text, hit areas, resize edges, maximize work area, and restore bounds. Exercise edge drag and Windows keyboard Snap. The hover Snap Layouts flyout is unavailable for the custom maximize button.
3. Open the brand menu with the mouse and F10. Test category hover, arrow keys, Tab, Enter, disabled items, Escape, and clicking outside. Check Help → About for the version and slogan.
4. Create enough tabs to overflow. Check scrolling, the selected tab's visibility, Ctrl+Tab and Ctrl+Shift+Tab, and access to plus and caption buttons. Switch from a long document to a short one and check that old text clears.
5. Right-click an inactive middle tab and verify Close others, left, and right relative to that tab. Test boundary-disabled actions. Middle-click a tab to close it. Test Copy file path and Reveal in File Explorer against a saved tab and confirm both are disabled for a new tab.
6. Invoke Close all with multiple dirty tabs and a clean tab. Discard the first draft and cancel the next prompt. Check that all tabs and drafts remain. Repeat while saving one draft, canceling a Save As picker, and then canceling the close. Verify the saved baseline and preserved drafts. Verify that successful Close all leaves one blank tab and that the title bar close button and Alt+F4 protect unsaved edits.
7. Open UTF-8 text with BOM, Cyrillic, emoji, and mixed line endings. Verify cursor coordinates, live counts, wrap, zoom, clipboard, undo, and redo. Save unchanged and compare bytes. Edit one line, save, and check the BOM and surviving line endings. Check invalid UTF-8 rejection and external modification protection. Confirm and cancel a Save As overwrite.


## Appearance and preferences

1. Check that clean tabs show only text and a close button. Edit a tab and check the dirty dot. Switch between tabs while motion is enabled.
2. Open File → Settings. Check both sections and that the dialog ends after Font size. Check the version in Help → About. Use Tab and arrow keys to change values. Switch between Dark and Light and inspect the editor, menus, tab context menu, pick lists, status bar, tooltips, and save prompts for contrast.
3. Select System. Change the Windows default app mode under Personalization → Colors while mono.notepad stays open. Verify both directions, then choose an explicit theme and verify that further Windows changes leave the chosen palette in place.
4. Set an installed editor font and 18 px. Verify the UI remains in Figtree and that English, Ukrainian, and emoji stay legible. Change zoom independently. With an unsaved selection, change settings and confirm the selection, caret, and undo history remain usable.
5. Turn off Animations and immediately switch tabs or open menus. Check instant feedback. Restart and verify the theme, animation state, font, and size. With a fresh preferences directory, verify Dark, animations on, and 15 px. Use a temporary test profile to check malformed configuration recovery.


## Menu motion and native-size text

1. With Animations on, click the application icon and use F10 to open the menu. Hover File, Edit, and View quickly, then enter and leave submenus with the arrow keys. Check that glyphs stay still while their opacity changes. Exercise rapid reopen, Escape, and an outside click. Click or type immediately after dismissal and check that the fading surface never receives the next input.
2. Repeat with a tab context menu. Open and dismiss Settings dropdowns and toggle Animations off while another transition is visible. Verify immediate feedback and persisted choices after restart.
3. On Windows, compare the accepted alpha.2.3 and alpha.3 at 100%, 125%, 150%, and 200% display scaling. Use the Windows scaling setting for the active monitor and keep its DPI compatibility overrides at the defaults. Move the open window between monitors of different scales if available. Capture native-resolution PNGs and compare at 1:1 pixel zoom.
4. Check Settings descriptions and section headings, the dropdown control and option list, menu labels and shortcuts, status readouts, tab titles, and About and confirmation labels in both themes. Record Windows version, scaling, and capture method. If softness remains, distinguish between the on-screen app and any resized copy of the capture.


## Phase 03 editor navigation and selection

1. Load short, multi-thousand-line, about 1 MB, and about 10 MB UTF-8 documents. Include English, Ukrainian and Cyrillic text, emoji, and a very long unwrapped line. Check scrollbar visibility, thumb size and position, drag both thumbs, page through their tracks, and use the wheel, Shift+wheel, Page Up and Down, and Ctrl+Home/End. Across wrapping, font, zoom, and resize changes, confirm that the caret and offsets stay within the viewport and that each tab restores its own view.
2. Hold the left button and drag across the editor, including on the viewport's last rows, at distant document positions, and on the long unwrapped line. Hold outside each edge, pause, reverse direction, and release. Check that selection follows immediately, the view scrolls while required and stops on release, and there is no flicker. Repeat with wrapping on and off, search highlights visible and hidden, Animations on and off, several editor font sizes and zoom levels, and Windows scaling at 100%, 125%, 150%, and 200%. Compare the same file against Phase 02.3.
3. Open Find with Ctrl+F and Replace with Ctrl+H. Check that typing leaves focus in the input, reopened text is selected, a short editor selection seeds Find, and F3, Shift+F3, arrows, and Enter move among correctly highlighted matches. Try an empty and absent query, case and whole-word options, and Unicode case folds. Search far down or right and verify the whole active match is visible when it fits. Check offsets after editing or switching tabs, and verify that Escape closes the topmost UI first.
4. Replace one and all, including an empty replacement and replacement containing the query. Test one-step undo and redo after Replace all. Use a mixed-ending BOM file and compare the saved file bytes to confirm unaffected line endings and the BOM survive.
5. Open Go to Line with Ctrl+G. Test line 1 in a blank tab, the last line after a trailing newline, a far line, a wrapped line, an empty value, zero, a negative number, overflow, and out-of-range input. Confirm Enter scrolls to the target and sends focus back to the editor.
6. Compare larger tab, status, application menu, context menu, Settings, confirmation, and About text at native size in Dark, Light, and System. Verify that Settings ends at Font size and About displays the version and primary slogan.


## Phase 03.1 memory and storage

1. Generate the exact 5 MiB fixture and verify the SHA-256 and 298,938 logical lines. Run the Windows memory sampler for Phase 03, Phase 03.1, and Windows Notepad using fresh processes and the same settings. Keep working set, private working set, private bytes, sampled peak, lifetime peak, and CPU counters separate. See the [memory procedure](../README.md#compare-memory-on-windows).
2. Drag the vertical thumb to both ends repeatedly, return to previously visited text, and switch between two large tabs. Exercise word wrap, zoom, Go to Line, and search navigation. Check for jumps, blank glyphs, or delayed selection as the layout cache refills.
3. Open and close Find using a dense query and a missing query. Replace All, undo, and redo across a large group of matches. Repeat the open and close cycle and record settled memory as well as opening and edit peaks.
4. Use a BOM file with mixed endings. Type, delete, paste Unicode, replace matches, then undo to the saved state and redo. Check cursor, selection, dirty marker, exact output bytes, external-file conflict protection, and unsaved-change confirmation.
