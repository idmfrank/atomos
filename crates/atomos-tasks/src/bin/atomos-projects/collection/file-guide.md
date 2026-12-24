# Offline card collection

Open index.html in a regular desktop browser. Choose **Save to new file** and pick a new, empty JSON file in a private local folder. Each successful edit updates that file. Wait for the verified save message. On return, open index.html and choose **Open data file** to select the same JSON file. Keep both files. Cards are plain text and are never sent to a service.

If direct saving is unavailable, use **Download copy** after each change. Open the latest copy and check the edited values before closing. In a browser with direct saving, **Open as copy** lets you work without changing the original. Keep a separate backup. If a save fails, keep the editor open and copy your changes before reopening. Avoid editing the file in other programs at the same time.

**Read earlier browser cards** looks for accessible cards in the original browser profile. It leaves the old storage alone. Review the result and save a new file. If no cards are accessible, only an existing copy can restore them.

Use up to 500 cards. The first field is required. Search all fields and filter by the second field. Run `node tests.js` for the local checks. In the standalone app, add two samples, edit one, remove the other and reopen the data file. Only the edited sample should remain. The workspace preview never opens or writes data files. See [OpenSpec](openspec/specs/).
