# Windows x64 smoke checklist

Run the executable from the **mono-notepad-windows-x64** artifact on Windows 10 and Windows 11. Record OS version, CI commit, and outcomes.

1. Launch the executable. Check the title, native frame, and absence of a console. Type immediately and verify the editor has focus, including on a scaled display.
2. Use Ctrl+N and Ctrl+T. Type independent text, then switch from a longer document to a shorter one and check that the old lines disappear. Inspect the dirty indicators and line, character, encoding, and zoom counters.
3. Open a UTF-8 file with BOM, Cyrillic, emoji, and mixed line endings. Save it unchanged and compare bytes. Edit a line, save, reopen, and verify its BOM and surviving line endings. Try opening an invalid UTF-8 file and verify the error leaves the current tab intact.
4. Select all, copy, cut, paste, undo, and redo. Test clipboard exchange with another native app and type using a Cyrillic keyboard layout.
5. Toggle word wrap with a long line, drag the horizontal scrollbar, and test Ctrl+Plus, Ctrl+Minus, Ctrl+0, and the numeric keypad.
6. Close a dirty tab and exercise Cancel, Discard, and Save. Cancel the Save As picker from a close prompt. Close the window with multiple dirty tabs and cancel after approving one discard. Verify the tabs and unsaved edits remain.
7. Save As to a different filename and check the tab title and contents. Confirm and cancel an overwrite from the native dialog. Modify a file externally and confirm Save reports the conflict while the editor retains its edits.
