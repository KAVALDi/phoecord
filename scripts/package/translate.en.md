# PhoeCord 1.4.3 · Translate integration 1 · Windows x86_64

Use an existing, working PhoeCord installation and a signed-in Phoenix. This unsigned portable preview includes the official built-ins and no ChannelTabs. The launcher reads the existing trusted PhoeCord CA in place. Never share or copy its key. Quit Phoenix from the tray. Leave the official installation untouched.

In CMD, compare the following digest with SHA256SUMS before extracting the complete archive to a new folder.

```cmd
certutil -hashfile phoecord-translate-native-1.4.3-integration.1-kavaldi-windows-x86_64.zip SHA256
```

Open CMD in the extracted folder. Run the first command, wait for chat, then run the second in another CMD in the same folder.

```cmd
powershell -ExecutionPolicy Bypass -File .\Start-Translate.ps1
powershell -ExecutionPolicy Bypass -File .\translate-diagnostics.ps1
```

Expect 1.4.3+translate-it1- followed by the commit in BUILD-ID.txt. The script checks the CLI and DLL and enables Translate in a fresh PhoeCord-Labs profile. This package disables PhoeCord self-updates and refuses an incompatible proxy. Phoenix account data remains shared. Check that session_found, cli_match, dll_verified, loader_match, proxy_match and proxy_session all equal 1 before testing. If not, stop and report only the version and counts.

Use non-sensitive text. Translation sends text to Google. Leave outgoing auto-translation off. Hover one of two consecutive messages, translate from the left toolbar action, then restore through the menu. Reverse the order. Check Markdown, mentions, attachments, timestamps, reactions and the translated label. With MessageLogger enabled, check for false edits and verify the original in a second client. Restore before editing your own messages because the editor or clipboard may read local text. Test a real edit while translation is pending. Check language search, explicit targets and interface language, then disable quickTranslate and replaceText to test the menu and card. Unsupported layouts can omit the toolbar action.

Quit Phoenix before returning to your normal shortcut. Keep or remove only the extracted preview and its own profile in %LOCALAPPDATA%\PhoeCord-Labs\<BUILD-ID>. Do not remove the trusted CA or official settings.
