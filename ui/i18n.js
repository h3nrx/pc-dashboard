// German texts. The app is written in English; this swaps every visible text while German is selected.
const LANG = (() => { try { return localStorage.getItem("lang") || "en"; } catch { return "en"; } })();
const LOC = LANG === "de" ? "de-DE" : "en-US";
// the desktop clock: how time and date are written. Until you pick one, the time zone decides
const REGIONS = { de: "de-DE", uk: "en-GB", us: "en-US" };
function region(r) {
  if (REGIONS[r]) return r;
  if (LANG === "de") return "de";
  const tz = Intl.DateTimeFormat().resolvedOptions().timeZone || "";
  return /^Europe\/(Berlin|Busingen|Vienna|Zurich)$/.test(tz) ? "de" : tz.startsWith("America/") ? "us" : "uk";
}
function clockText(r, seconds) {
  const loc = REGIONS[region(r)], d = new Date(), us = loc === "en-US";
  return {
    time: d.toLocaleTimeString(loc, { hour: us ? "numeric" : "2-digit", minute: "2-digit", second: seconds ? "2-digit" : undefined, hour12: us }),
    date: d.toLocaleDateString(loc, { weekday: "long", day: "numeric", month: "long" }),
  };
}
const DE = {
  // navigation, general
  "Overview": "Übersicht", "Storage": "Speicher", "Startup apps": "Autostart", "Settings": "Einstellungen",
  "Clean up and see what eats your space": "Aufräumen und sehen, was Platz frisst",
  "Everything that launches when Windows starts": "Alles, was mit Windows startet",
  "Desktop themes found on this PC": "Desktop-Themes, die auf diesem PC gefunden wurden",
  "Customize": "Anpassen", "Looks, widgets and which tabs you see": "Looks, Widgets und welche Tabs du siehst", "How the app works": "Wie die App arbeitet", "You": "Du", 
  "Uptime": "Laufzeit", "Cancel": "Abbrechen", "Yes, do it": "Ja, machen", "Save": "Speichern", "Saving …": "Speichert …", "Loading …": "Lädt …",
  "Minimize": "Minimieren", "Close": "Schließen", "System": "System", "Shortcut": "Verknüpfung", "Task": "Aufgabe",
  // overview
  "Set up": "Einrichten", "Set up Jarvis": "Jarvis einrichten", "Click to set up Jarvis": "Klicken, um Jarvis einzurichten", "Talk key": "Sprechtaste", "hold it to talk": "zum Sprechen halten",
  "Click, then press a key or a mouse button": "Klicken, dann eine Taste oder Maustaste drücken", "Mouse back": "Maus zurück", "Mouse forward": "Maus vor", "Mouse wheel button": "Mausrad-Taste",
  "That key already belongs to Clips.": "Die Taste gehört schon zu den Clips.", "That key already belongs to Jarvis.": "Die Taste gehört schon Jarvis.",
  "free": "frei", "used": "belegt", "total": "gesamt", "Processor load": "Prozessorlast", "Memory": "Arbeitsspeicher", "GPU": "Grafikkarte",
  "No graphics card found": "Keine Grafikkarte gefunden", "Can be cleaned": "Kann weg", "searching": "sucht", "all clean": "alles sauber",
  "only stuff to review": "nur Sachen zum Prüfen", "Desktop themes": "Desktop-Themes", "turned on": "eingeschaltet",
  // jarvis
  "Checking …": "Prüft …", "API keys": "API-Keys", "Not installed": "Nicht installiert", "Offline": "Offline", "Online": "Online",
  "Listening": "Hört zu", "Thinking": "Denkt nach", "Speaking": "Spricht", "Starting …": "Startet …", "Jarvis is starting …": "Jarvis startet …",
  "Click here to set up Jarvis.": "Klick hier, um Jarvis einzurichten.", "Needs Python": "Braucht Python", "needed for Jarvis": "braucht Jarvis", "Download": "Herunterladen", "Hold to talk": "Zum Sprechen halten", 
  "Every part can run on this PC, free and without limits, or online with your own key.": "Jeder Teil kann auf diesem PC laufen, kostenlos und ohne Limit, oder online mit deinem eigenen Key.",
  "Brain": "Gehirn", "understands and acts": "versteht und handelt", "Ears": "Ohren", "turn speech into text": "machen Sprache zu Text", "Voice": "Stimme", "reads the answers out": "liest die Antworten vor",
  "This PC": "Dieser PC", "API key": "API-Key", "Qwen 4B with Ollama": "Qwen 4B mit Ollama", "Downloaded": "Heruntergeladen", "Unpacking …": "Entpackt …", "Packages …": "Pakete …", "Model …": "Modell …",
  "Phone calls": "Anrufe", "Jarvis rings you on Discord": "Jarvis ruft dich über Discord an", "How it works": "So geht's", "Discord calls": "Discord-Anrufe",
  "Jarvis needs a Discord account of his own that is friends with you. Discord does not allow programs to use a normal account and can close it, so never use your own.": "Jarvis braucht einen eigenen Discord-Account, der mit dir befreundet ist. Discord erlaubt nicht, dass Programme einen normalen Account benutzen, und kann ihn sperren. Nimm also nie deinen eigenen.",
  "Token of Jarvis' account": "Token von Jarvis' Account", "Connecting …": "Verbindet …", "Test call": "Testanruf", "Calling …": "Ruft an …", "Calls": "Ruft an:",
  "Also call for events and to-dos": "Auch bei Terminen und To-dos anrufen", "Whom may Jarvis call?": "Wen darf Jarvis anrufen?", "Enter the token first.": "Trag zuerst den Token ein.",
  "Jarvis' account has no friends yet. Send it a friend request and accept it there.": "Jarvis' Account hat noch keine Freunde. Schick ihm eine Freundschaftsanfrage und nimm sie dort an.",
  "The call worked": "Der Anruf hat geklappt", "Nobody picked up. Jarvis left a message.": "Niemand hat abgehoben. Jarvis hat eine Nachricht hinterlassen.",
  "Brain: download it first": "Gehirn: erst herunterladen", "Ears: download it first": "Ohren: erst herunterladen", "Voice: download it first": "Stimme: erst herunterladen",
  "The saved Discord token cannot be read. Enter it again.": "Der gespeicherte Discord-Token lässt sich nicht lesen. Trag ihn neu ein.", "Calls are not set up yet": "Anrufe sind noch nicht eingerichtet",
  "Wait until the download is done": "Warte, bis der Download fertig ist",
  "That does not look like a Discord token.": "Das sieht nicht nach einem Discord-Token aus.", "Windows could not encrypt the token.": "Windows konnte den Token nicht verschlüsseln.",
  "Download failed. Check your internet connection. It goes on from here when you try again.": "Download fehlgeschlagen. Prüf deine Internetverbindung. Beim nächsten Versuch geht es hier weiter.",
  "This needs Python 3.12, 3.13 or 3.14 (64 bit).": "Dafür brauchst du Python 3.12, 3.13 oder 3.14 (64 Bit).",
  "Get a key": "Key holen", "Language": "Sprache", "Saved. Jarvis restarted.": "Gespeichert. Jarvis wurde neu gestartet.",
  "Jarvis folder not found.": "Jarvis-Ordner nicht gefunden.", "Could not save the keys (write was blocked).": "Keys konnten nicht gespeichert werden (Schreiben blockiert).",
  "Jarvis did not start. Check that Python works, then try again.": "Jarvis ist nicht gestartet. Prüf, ob Python funktioniert, und versuch es nochmal.",
  // storage
  "Clean up": "Aufräumen", "Everything goes to the Recycle Bin, so you can always get it back.": "Alles landet im Papierkorb, du kannst es also immer zurückholen.",
  "Looking for junk …": "Sucht nach Müll …", "Selected": "Ausgewählt", "Move to Recycle Bin": "In den Papierkorb", "Biggest folders": "Größte Ordner",
  "What takes up the most space on C:": "Was auf C: am meisten Platz braucht", "Scan": "Scannen", "Scan again": "Nochmal scannen", "Scanning …": "Scannt …", "Measuring folders …": "Misst Ordner …",
  "Hit “Scan”. Takes about a minute.": "Drück auf „Scannen“. Dauert etwa eine Minute.", "Nothing to clean. Spotless!": "Nichts aufzuräumen. Blitzblank!", "Safe": "Sicher", "Review": "Prüfen",
  "Move to Recycle Bin?": "In den Papierkorb verschieben?", "These will be moved to the Recycle Bin. You can restore them from there.": "Das kommt in den Papierkorb. Du kannst es von dort wiederherstellen.",
  "Cleaning …": "Räumt auf …", "Open in Explorer": "Im Explorer öffnen", "That folder doesn't exist anymore": "Den Ordner gibt es nicht mehr",
  "Old CapCut versions": "Alte CapCut-Versionen", "Temporary files": "Temporäre Dateien", "Crash dumps": "Absturzberichte", "Old Medal clips": "Alte Medal-Clips", "Old installers in Downloads": "Alte Installer in Downloads",
  // startup
  "Starts with Windows": "Startet mit Windows", "Turning something off doesn't delete it, same as in Task Manager.": "Ausschalten löscht nichts, genau wie im Task-Manager.",
  "Leftovers of removed apps": "Reste von entfernten Apps", "Enabled": "Eingeschaltet", "Disabled": "Ausgeschaltet", "Remove this leftover entry": "Diesen Rest entfernen",
  "Remove leftover entry?": "Rest entfernen?", "This app isn't installed anymore. Only the dead startup entry gets removed.": "Die App ist nicht mehr installiert. Nur der tote Autostart-Eintrag wird entfernt.",
  "not installed": "nicht installiert", "Removed": "Entfernt", "Starts with Windows again": "Startet wieder mit Windows", "Won't start with Windows anymore": "Startet nicht mehr mit Windows",
  "This is a system entry, it needs admin rights.": "Das ist ein Systemeintrag, er braucht Adminrechte.", "That app is still installed. Just switch it off instead.": "Die App ist noch installiert. Schalte sie einfach aus.",
  // themes
  "Your desktop looks": "Deine Desktop-Looks", "Switch any of them on or off. Nothing gets deleted.": "Schalte alles einzeln an oder aus. Nichts wird gelöscht.",
  "Turned on": "Eingeschaltet", "Turned off": "Ausgeschaltet", "That didn't work": "Das hat nicht geklappt",
  "Boot screen": "Startbildschirm", "Screensaver": "Bildschirmschoner", "Taskbar icons": "Taskleisten-Icons", "Cursors": "Mauszeiger", "Discord theme": "Discord-Theme",
  "Chrome loading bar right after login": "Chrom-Ladebalken direkt nach der Anmeldung", "F6 toggles it, every other key is locked": "F6 schaltet ihn um, alle anderen Tasten sind gesperrt",
  "Chrome icons for Discord, Spotify, Chrome …": "Chrom-Icons für Discord, Spotify, Chrome …", "Chrome pointers with loading animation": "Chrom-Zeiger mit Ladeanimation",
  "No desktop themes on this PC.": "Keine Desktop-Themes auf diesem PC.", "Glass with chrome accents, via Vencord": "Glas mit Chrom-Akzenten, über Vencord",
  // clip editor
  "Cut": "Schneiden", "Split": "Teilen", "Delete part": "Teil löschen", "Restore": "Zurückholen", "Mute part": "Teil stumm", "Sound on": "Ton an",
  "Stop": "Stopp", "Saved as a new clip": "Als neuer Clip gespeichert", "At least one part has to stay": "Mindestens ein Teil muss bleiben",
  "Nothing left to save": "Nichts mehr übrig zum Speichern", "The clip is still loading, try again in a second": "Der Clip lädt noch, versuch es gleich nochmal",
  "Play / pause (Space)": "Abspielen / Pause (Leertaste)", "Cut at the white line (S)": "An der weißen Linie teilen (S)", "Selected part (Del)": "Ausgewählter Teil (Entf)",
  "Remove mic": "Mikro entfernen", "Removing …": "Entfernt …", "Saves a copy with only the PC sound": "Speichert eine Kopie nur mit dem PC-Sound",
  "Saved as a new clip without your mic": "Als neuer Clip ohne dein Mikro gespeichert", "This clip has no separate microphone": "In diesem Clip ist das Mikrofon nicht getrennt gespeichert",
  "Selected part (M)": "Ausgewählter Teil (M)", "Undo (Ctrl + Z)": "Rückgängig (Strg + Z)",
  // clips
  "Your whole screen, saved whenever something good happens": "Dein ganzer Bildschirm, gespeichert wenn was Gutes passiert",
  "Clip": "Clip", "Recording": "Aufnahme", "Clipping is on": "Clippen ist an", "Clipping is off": "Clippen ist aus", "Long recording": "Lange Aufzeichnung",
  "Switch it on to keep the last seconds of your screen.": "Schalte es an, um die letzten Sekunden deines Bildschirms zu behalten.",
  "Runs in the background, also with the window closed.": "Läuft im Hintergrund, auch wenn das Fenster zu ist.",
  "Saves what just happened": "Speichert, was gerade passiert ist", "Records until you stop it": "Nimmt auf, bis du stoppst", "Switch clipping on first": "Schalte erst das Clippen an", "Recording now": "Nimmt gerade auf",
  "Save clip": "Clip speichern", "Start recording": "Aufnahme starten", "Stop recording": "Aufnahme stoppen", "Length": "Länge", "Hotkey": "Taste",
  "Click, then press the new key. Backspace = no key.": "Klicken, dann neue Taste drücken. Rücktaste = keine Taste.", "Type a length, like 45, 90s, 2 min or 1:30": "Länge eintippen, z. B. 45, 90s, 2 min oder 1:30",
  "Press a key …": "Taste drücken …", "None": "Keine", "Open folder": "Ordner öffnen", "No clips yet.": "Noch keine Clips.", "All": "Alle", "Clips": "Clips", "Recordings": "Aufnahmen", "Nothing here yet.": "Hier ist noch nichts.",
  "Copy": "Kopieren", "Show file": "Datei zeigen", "Delete": "Löschen", "Delete this clip?": "Diesen Clip löschen?", "It goes to the Recycle Bin.": "Er kommt in den Papierkorb.", "Moved to the Recycle Bin": "In den Papierkorb verschoben",
  "Copied. Paste it into Discord with Ctrl + V.": "Kopiert. In Discord mit Strg + V einfügen.", "Saved": "Gespeichert", "Recording started": "Aufnahme läuft", "Clipping is off": "Clippen ist aus",
  "Type something like 45 s, 2 min or 1:30": "Schreib z. B. 45 s, 2 min oder 1:30", "Between 5 seconds and 10 minutes": "Zwischen 5 Sekunden und 10 Minuten",
  "That key can't be used. Try F9 or Alt + a letter.": "Die Taste geht nicht. Nimm z. B. F9 oder Alt + Buchstabe.", "Clip and recording need different keys.": "Clip und Aufnahme brauchen verschiedene Tasten.",
  "Nothing recorded yet, try again in a few seconds": "Noch nichts aufgenommen, probier es in ein paar Sekunden nochmal", "Not enough free space to record": "Zu wenig Speicherplatz zum Aufnehmen",
  "Almost no space left on the drive, clipping was turned off": "Fast kein Platz mehr auf dem Laufwerk, Clipping wurde ausgeschaltet", "Not enough free space to save the clip": "Zu wenig Speicherplatz, um den Clip zu speichern",
  "Almost no space left, recording stopped": "Fast kein Platz mehr, Aufnahme gestoppt", "The recorder did not start": "Der Rekorder ist nicht gestartet", "That clip is gone": "Den Clip gibt es nicht mehr",
  "The recorder is not installed yet": "Der Rekorder ist noch nicht installiert", "Download the recorder?": "Rekorder herunterladen?", "Recorder installed": "Rekorder installiert",
  "Clips and AirPlay need ffmpeg, a free recorder. It is loaded once from GitHub.": "Clips und AirPlay brauchen ffmpeg, einen kostenlosen Rekorder. Er wird einmal von GitHub geladen.",
  "Already downloading": "Lädt schon", "Download failed. Check your internet connection.": "Download fehlgeschlagen. Prüf deine Internetverbindung.",
  "The download is damaged, nothing was changed": "Der Download ist beschädigt, es wurde nichts geändert", "Could not unpack the recorder": "Der Rekorder konnte nicht entpackt werden",
  "On": "An", "Off": "Aus", "Screen clips": "Bildschirm-Clips",
  // tabs, looks, updates
  "Hide": "Ausblenden", "Show all tabs": "Alle Tabs zeigen", "Visible tabs": "Sichtbare Tabs", "You can also right-click a tab to hide it. Customize and Settings always stay.": "Du kannst Tabs auch per Rechtsklick ausblenden. Anpassen und Einstellungen bleiben immer.",
  "Save and record your screen": "Bildschirm clippen und aufnehmen", "Clean up and find big folders": "Aufräumen und große Ordner finden", "What launches with Windows": "Was mit Windows startet", "Voice assistant on the overview": "Sprachassistent auf der Übersicht",
  "Appearance": "Aussehen", "Pick a look for the dashboard": "Such dir einen Look fürs Dashboard aus", "Animations": "Animationen", "Snow, rain, fog and lights": "Schnee, Regen, Nebel und Lichter",
  "Grey glass": "Graues Glas", "Christmas": "Weihnachten", "Snow, garland and a sleigh": "Schnee, Girlande und ein Schlitten", "Rain": "Regen", "Rainy window at night": "Regenfenster bei Nacht", "Forest": "Wald", "Fog over the pines": "Nebel über den Kiefern",
  "Your picture": "Dein Bild", "Any picture from your PC": "Irgendein Bild von deinem PC", "Any picture from your PC. A copy is kept in the app.": "Irgendein Bild von deinem PC. Die App behält eine Kopie.",
  "Choose picture": "Bild wählen", "That picture is too big (over 40 MB)": "Das Bild ist zu groß (über 40 MB)", "Pick a JPG, PNG, WebP, BMP or GIF picture": "Wähl ein JPG-, PNG-, WebP-, BMP- oder GIF-Bild",
  "That picture can't be read": "Das Bild lässt sich nicht lesen",
  "Desktop widgets": "Desktop-Widgets", "A clock and your PC values right on the wallpaper, below all windows": "Eine Uhr und deine PC-Werte direkt auf dem Hintergrund, unter allen Fenstern",
  "Move widgets": "Widgets verschieben", "Finish": "Fertig", "Clock": "Uhr", "Time and date": "Uhrzeit und Datum", "PC values": "PC-Werte",
  "Processor, graphics card and memory, live": "Prozessor, Grafikkarte und Arbeitsspeicher, live", "Time and date style": "Uhrzeit und Datum", "Germany": "Deutschland", "UK": "UK", "USA": "USA", "Show seconds": "Sekunden zeigen", "On the clock": "Auf der Uhr",
  "Dark card behind them": "Dunkle Karte dahinter", "Easier to read on a bright wallpaper": "Besser lesbar auf hellem Hintergrund",
  "Size of the dashboard": "Größe des Dashboards", "Also with Ctrl and the mouse wheel. You can pull the window bigger or smaller at its edges.": "Geht auch mit Strg und dem Mausrad. Das Fenster kannst du an den Rändern größer oder kleiner ziehen.",
  "Back to 100 %": "Zurück auf 100 %", "Smaller": "Kleiner", "Larger": "Größer", "Maximize": "Maximieren", "Restore": "Verkleinern",
  "How big the widgets are": "Wie groß die Widgets sind", "Large": "Groß", "Drag the widgets where you want them, then press Finish": "Zieh die Widgets dahin, wo du sie willst, und drück dann auf Fertig",
  "Your name": "Dein Name", "Shown at the top left": "Steht oben links", "Updates": "Updates", "Check": "Suchen", "Install": "Installieren", "Installed": "Installiert", "New": "Neu", "Restarting …": "Startet neu …",
  "Update found": "Update gefunden", "Everything is up to date": "Alles ist aktuell", "Nothing published yet.": "Noch nichts veröffentlicht.", "GitHub could not be reached": "GitHub ist nicht erreichbar",
  "You already have the newest version": "Du hast schon die neueste Version",
  // settings
  "General": "Allgemein", "How the app behaves": "Wie sich die App verhält", "Everything in the app, including the tray menu": "Alles in der App, auch das Menü neben der Uhr",
  "Start with Windows": "Mit Windows starten", "Opens by itself when you log in": "Öffnet sich von selbst, wenn du dich anmeldest",
  "Start in the background": "Im Hintergrund starten", "At Windows start only the icon next to the clock appears": "Beim Windows-Start erscheint nur das Icon neben der Uhr",
  "Keep running when closed": "Beim Schließen weiterlaufen", "Otherwise the X quits the app and stops clipping": "Sonst beendet das X die App und das Clippen",
  "Recording settings": "Aufnahme-Einstellungen", "For clips and long recordings": "Für Clips und lange Aufzeichnungen",
  "Microphone": "Mikrofon", "Records your voice along with the PC sound. You can remove it from a clip later": "Nimmt deine Stimme zusammen mit dem PC-Sound auf. Du kannst sie später aus einem Clip entfernen", "Sound when saved": "Ton beim Speichern", "Short tone, so you know it worked": "Kurzer Ton, damit du weißt, dass es geklappt hat",
  "Frames per second": "Bilder pro Sekunde", "60 is smoother, 30 makes smaller files": "60 ist flüssiger, 30 macht kleinere Dateien", "Quality": "Qualität", "Higher looks better but needs more space": "Höher sieht besser aus, braucht aber mehr Platz",
  "Small": "Klein", "Normal": "Normal", "High": "Hoch", "Save folder": "Speicherordner", "Change": "Ändern",
  "Starts with Windows now": "Startet jetzt mit Windows", 
  // sidebar
  "Notes": "Notizen", "Games & media": "Spiele & Medien", "Tools": "Tools", "Themes": "Themes",
  "Collapse sidebar": "Seitenleiste einklappen", "Expand sidebar": "Seitenleiste ausklappen",
  "Crosshair and ping": "Fadenkreuz und Ping", "What's playing and the volume of every app": "Was läuft und die Lautstärke jeder App",
  "Sticky notes that stay on top of everything": "Notizzettel, die über allem bleiben", "Now playing and volume per app": "Läuft gerade und Lautstärke pro App",
  "Sticky notes on top of everything": "Notizzettel über allem",
  // gaming
  "Crosshair": "Fadenkreuz", "Sits in the middle of your screen. Works in borderless and windowed games.": "Sitzt in der Mitte deines Bildschirms. Klappt in Spielen im Fenster- oder randlosen Modus.",
  "Shape": "Form", "Cross": "Kreuz", "Circle": "Kreis", "Dot": "Punkt", "Color": "Farbe", "Any color": "Beliebige Farbe", "Size": "Größe", "Thickness": "Dicke",
  "Gap": "Abstand", "Opacity": "Deckkraft", "Center dot": "Mittelpunkt", "Outline": "Umrandung", "turns it on and off in game": "schaltet es im Spiel an und aus",
  "Crosshair on": "Fadenkreuz an", "Crosshair off": "Fadenkreuz aus", "Invalid color": "Ungültige Farbe", "Invalid value": "Ungültiger Wert",
  "How fast servers answer, measured every 2 seconds": "Wie schnell Server antworten, alle 2 Sekunden gemessen", "Add a server, like 1.1.1.1": "Server hinzufügen, z. B. 1.1.1.1",
  "Add": "Hinzufügen", "Remove": "Entfernen", "Add a server to see its ping.": "Füge einen Server hinzu, um seinen Ping zu sehen.", "no answer": "keine Antwort",
  "That doesn't look like a server address": "Das sieht nicht wie eine Serveradresse aus", "Already in the list": "Schon in der Liste", "12 servers at most": "Höchstens 12 Server",
  // sound
  "Now playing": "Läuft gerade", "Nothing is playing": "Gerade läuft nichts", "Start a song in Spotify or anywhere else.": "Starte einen Song in Spotify oder woanders.",
  "Previous": "Zurück", "Next": "Weiter", "Volume": "Lautstärke", "All sounds": "Alle Sounds", "System sounds": "Systemsounds", "Mute": "Stumm", "Unmute": "Ton an",
  "No app is playing sound right now.": "Gerade spielt keine App Ton ab.", "Play": "Abspielen",
  "That key is already used in this app.": "Die Taste wird in der App schon benutzt.", 
  // notes
  "New note": "Neue Notiz", "Click-through": "Durchklicken", "Notes stay visible, but the mouse goes to the game below": "Notizen bleiben sichtbar, aber die Maus geht ans Spiel darunter",
  "No notes yet. A new note appears at the top right of your screen.": "Noch keine Notizen. Eine neue Notiz erscheint oben rechts auf dem Bildschirm.",
  "Empty note": "Leere Notiz", "Hide from screen": "Vom Bildschirm ausblenden", "Show on screen": "Auf dem Bildschirm zeigen", "Delete this note?": "Diese Notiz löschen?",
  "Notes are not kept in the Recycle Bin, it is gone for good.": "Notizen landen nicht im Papierkorb, sie ist dann endgültig weg.", "just now": "gerade eben",
  "Notes: click-through on": "Notizen: Durchklicken an", "Notes: click-through off": "Notizen: Durchklicken aus", "That's a lot of notes. Delete one first.": "Das sind viele Notizen. Lösch erst eine.",
  "Note not found": "Notiz nicht gefunden", "Checklist": "Checkliste", "Color and opacity": "Farbe und Deckkraft", "Hide (it stays in the app)": "Ausblenden (bleibt in der App)", "Write something …": "Schreib etwas …",
  // AirPlay quality
  "Picture quality": "Bildqualität",
  "The size your iPad is asked to send. Takes effect when you connect again": "Die Größe, die dein iPad senden soll. Gilt ab der nächsten Verbindung",
  "Maximum · 4K": "Maximal · 4K",
  "High · 1440p": "Hoch · 1440p",
  "Standard · 1080p": "Standard · 1080p",
  // Apple-like calendar
  "Day": "Tag",
  "Week": "Woche",
  "Month": "Monat",
  "Year": "Jahr",
  "New event": "Neuer Termin",
  "Edit event": "Termin bearbeiten",
  "all-day": "ganztägig",
  "Location": "Ort",
  "URL": "URL",
  "Edit": "Bearbeiten",
  "Repeats": "Wiederholt sich",
  "No notes": "Keine Notizen",
  "No notes yet. Click Edit to add some.": "Noch keine Notizen. Klick auf Bearbeiten, um welche hinzuzufügen.",
  "Notes, for example the topics for a test": "Notizen, zum Beispiel die Themen für einen Test",
  "This link can't be opened": "Dieser Link lässt sich nicht öffnen",
  // to-dos + calendar
  "To-dos": "To-dos",
  "Calendar": "Kalender",
  "What you want to get done": "Was du erledigen willst",
  "Your events, also from the Apple Calendar": "Deine Termine, auch aus dem Apple-Kalender",
  "Add a to-do …": "Neue Aufgabe …",
  "Today": "Heute",
  "Tomorrow": "Morgen",
  "Yesterday": "Gestern",
  "Pick a day": "Tag wählen",
  "Add": "Hinzufügen",
  "Done": "Erledigt",
  "Not done": "Nicht erledigt",
  "Delete done": "Erledigte löschen",
  "Reminder on": "Erinnerung an",
  "Reminder off": "Erinnerung aus",
  "Overdue": "Überfällig",
  "Next 7 days": "Nächste 7 Tage",
  "Later": "Später",
  "No date": "Ohne Datum",
  "All done": "Alles erledigt",
  "Nothing to do yet": "Noch nichts zu tun",
  "Enjoy the free time.": "Genieß die freie Zeit.",
  "Type a to-do above and press Enter.": "Schreib oben eine Aufgabe und drück Enter.",
  "open": "offen",
  "overdue": "überfällig",
  "Delete done to-dos?": "Erledigte Aufgaben löschen?",
  "They are gone for good, to-dos are not kept in the Recycle Bin.": "Sie sind dann endgültig weg, Aufgaben landen nicht im Papierkorb.",
  "Event": "Termin",
  "Title": "Titel", "No end": "Ohne Ende",
  "All day": "Ganztägig",
  "Close": "Schließen",
  "more": "weitere",
  "Syncing …": "Synchronisiert …",
  "iCloud: problem": "iCloud: Problem",
  "To-do": "Aufgabe",
  "Nothing planned": "Nichts geplant",
  "No reminder": "Keine Erinnerung",
  "At the start": "Zum Beginn",
  "5 min before": "5 Min. vorher",
  "10 min before": "10 Min. vorher",
  "15 min before": "15 Min. vorher",
  "30 min before": "30 Min. vorher",
  "1 hour before": "1 Std. vorher",
  "2 hours before": "2 Std. vorher",
  "1 day before": "1 Tag vorher",
  "Only in the dashboard": "Nur im Dashboard",
  "This event repeats. Change it on your iPhone.": "Dieser Termin wiederholt sich. Ändere ihn auf deinem iPhone.",
  "Delete this event?": "Diesen Termin löschen?",
  "It is also deleted on your iPhone and in iCloud.": "Er wird auch auf deinem iPhone und in iCloud gelöscht.",
  "Reminders": "Erinnerungen",
  "A small card pops up at the bottom right, also when the app is in the background": "Unten rechts erscheint eine kleine Karte, auch wenn die App im Hintergrund läuft",
  "For events and to-dos with a bell": "Für Termine und Aufgaben mit Glocke",
  "Default for new events": "Standard für neue Termine",
  "You can change it for every event": "Lässt sich bei jedem Termin ändern",
  "Apple Calendar": "Apple-Kalender",
  "Events from your iPhone here, and events from here on your iPhone": "Termine vom iPhone hier, und Termine von hier auf dem iPhone",
  "Create an app-specific password named \"PC Dashboard\":": "Erstelle ein anwendungsspezifisches Passwort namens „PC Dashboard“:",
  "→ Sign-In and Security → App-Specific Passwords → + (two-factor authentication has to be on)": "→ Anmeldung und Sicherheit → Kachel „Anwendungsspezifische Passwörter“ → + (Zwei-Faktor-Authentifizierung muss an sein)",
  "Enter your Apple ID and that password here. Windows stores it encrypted, only for your Windows account.": "Gib hier deine Apple-ID und dieses Passwort ein. Windows speichert es verschlüsselt, nur für dein Windows-Konto.",
  "Apple ID (email)": "Apple-ID (E-Mail)",
  "App-specific password": "Anwendungsspezifisches Passwort",
  "Connect": "Verbinden",
  "Connecting …": "Verbindet …",
  "New events go to": "Neue Termine landen in",
  "When you make an event here": "Wenn du hier einen Termin erstellst",
  "Sync now": "Jetzt synchronisieren",
  "Disconnect": "Trennen",
  "Problem": "Problem",
  "read only": "nur lesen",
  "Not synced yet": "Noch nicht synchronisiert",
  "Synced just now": "Gerade synchronisiert",
  "Apple Calendar connected": "Apple-Kalender verbunden",
  "Disconnect the Apple Calendar?": "Apple-Kalender trennen?",
  "Your events stay on your iPhone and in iCloud. Here they are removed, and the password is deleted.": "Deine Termine bleiben auf dem iPhone und in iCloud. Hier werden sie entfernt, und das Passwort wird gelöscht.",
  "Your list, with reminders": "Deine Liste, mit Erinnerungen",
  "Events, also with the Apple Calendar": "Termine, auch mit dem Apple-Kalender",
  "The event needs a title": "Der Termin braucht einen Titel",
  "Repeating events can only be changed on your iPhone": "Wiederkehrende Termine lassen sich nur auf dem iPhone ändern",
  "Enter the email address of your Apple ID": "Gib die E-Mail-Adresse deiner Apple-ID ein",
  "An app-specific password looks like abcd-efgh-ijkl-mnop": "Ein anwendungsspezifisches Passwort sieht so aus: abcd-efgh-ijkl-mnop",
  "Windows could not encrypt the password": "Windows konnte das Passwort nicht verschlüsseln",
  "Apple ID or app-specific password is wrong": "Apple-ID oder anwendungsspezifisches Passwort ist falsch",
  "iCloud did not name your calendars": "iCloud hat keine Kalender genannt",
  "No internet connection": "Keine Internetverbindung",
  "Unexpected calendar address": "Unerwartete Kalenderadresse",
  "Bad answer from iCloud": "Ungültige Antwort von iCloud",
  // airplay
  "AirPlay": "AirPlay", "Mirror your iPad or iPhone to this PC": "Spiegle dein iPad oder iPhone auf diesen PC", "Mirror your iPad to this PC": "Spiegle dein iPad auf diesen PC",
  "AirPlay is off": "AirPlay ist aus", "Your device found this PC": "Dein Gerät hat diesen PC gefunden", "Waiting for your iPad": "Wartet auf dein iPad",
  "Switch it on so your iPad or iPhone can find this PC.": "Schalte es an, damit dein iPad oder iPhone diesen PC findet.",
  "Mirroring": "Spiegelt", "Connected": "Verbunden", "Connecting …": "Verbindet …", "Shown in Screen Mirroring, in the same Wi-Fi.": "Erscheint unter Bildschirmsynchronisierung, im selben WLAN.",
  "Open Control Center on your iPad or iPhone": "Öffne das Kontrollzentrum auf deinem iPad oder iPhone", "Tap Screen Mirroring": "Tippe auf Bildschirmsynchronisierung",
  "Pick this PC from the list": "Wähle diesen PC aus der Liste", "Name of this PC": "Name dieses PCs", "What your iPad shows in the list": "So zeigt ihn dein iPad in der Liste an",
  "Same Wi-Fi": "Selbes WLAN", "The iPad and this PC have to be in the same network": "iPad und PC müssen im selben Netzwerk sein",
  "Windows Firewall": "Windows-Firewall", "Allow the app when Windows asks the first time, otherwise the iPad can't find it": "Erlaube die App, wenn Windows beim ersten Mal fragt, sonst findet das iPad sie nicht",
  "Enter this code on your iPad": "Gib diesen Code auf deinem iPad ein", "Enter the code on your iPad": "Gib den Code auf deinem iPad ein",
  "Ask for a code": "Nach einem Code fragen", "A new device has to enter a 4-digit code once, so nobody else in the Wi-Fi can mirror to this PC": "Ein neues Gerät muss einmal einen 4-stelligen Code eingeben, damit niemand sonst im WLAN auf diesen PC spiegeln kann",
  "Paired devices": "Gekoppelte Geräte", "Forget all": "Alle vergessen", "None yet": "Noch keine", "Only once per device": "Nur einmal pro Gerät", "1 device can connect without a code": "1 Gerät kann sich ohne Code verbinden",
  "The AirPlay port is used by another program": "Der AirPlay-Port wird von einem anderen Programm benutzt", "The name can't be empty": "Der Name darf nicht leer sein",
  // hotkeys
  "Hotkeys": "Tasten", "Every key of the app in one place. Click a key, then press the new one. Backspace = no key.": "Alle Tasten der App an einem Ort. Auf eine Taste klicken, dann die neue drücken. Rücktaste = keine Taste.",
  "Start / stop recording": "Aufnahme starten / stoppen", "Crosshair on / off": "Fadenkreuz an / aus", "Notes click-through": "Notizen durchklicken",
  "Talk to Jarvis": "Mit Jarvis sprechen", "Hold it while you talk": "Beim Sprechen gedrückt halten", "Not set up": "Nicht eingerichtet",
  // downloads
  "Sorts loose files into folders by type. Unknown files stay where they are.": "Sortiert lose Dateien nach Typ in Ordner. Unbekannte Dateien bleiben, wo sie sind.",
  "Sort now": "Jetzt sortieren", "Sort automatically": "Automatisch sortieren", "Every 10 minutes. Files that are still downloading are left alone.": "Alle 10 Minuten. Dateien, die noch laden, bleiben unberührt.",
  "Images": "Bilder", "Music": "Musik", "Documents": "Dokumente", "Archives": "Archive", "Installers": "Installer", "Everything is sorted": "Alles ist sortiert",
  "Old installers, probably already installed": "Alte Installer, wahrscheinlich schon installiert", "Nothing to sort": "Nichts zu sortieren", "Nothing to undo": "Nichts rückgängig zu machen",
  // top bar + tiling
  "Refresh": "Aktualisieren", "Start": "Starten", "Colors": "Farben", "Background": "Hintergrund", "Text": "Text", "Height": "Höhe", "Name": "Name", "Glass": "Glas", "in use": "aktiv", "Theme": "Theme", "File": "Datei", 
  "App": "App", 
  "Folder": "Ordner",
  "The recorder keeps failing. Trying again in 5 minutes": "Die Aufnahme klappt gerade nicht. Neuer Versuch in 5 Minuten",
  "Deck": "Deck", "An old phone or tablet as a remote for this PC": "Ein altes Handy oder Tablet als Fernbedienung für diesen PC", "Deck is off": "Deck ist aus", "Deck is on": "Deck ist an", "Set a password first, then switch it on.": "Lege zuerst ein Passwort fest, dann schalte es ein.", "Switch it on to use an old phone or tablet as a remote.": "Schalte es ein, um ein altes Handy oder Tablet als Fernbedienung zu nutzen.", "Open it on your phone or tablet": "Öffne es auf deinem Handy oder Tablet", "No network found": "Kein Netzwerk gefunden", "Put your phone or tablet in the same Wi-Fi as this PC": "Verbinde dein Handy oder Tablet mit demselben WLAN wie diesen PC", "Scan the code with its camera, or type the address into the browser": "Scanne den Code mit der Kamera oder tippe die Adresse in den Browser", "Enter your password. On an iPhone or iPad: Share → Add to Home Screen, then it runs in full screen": "Gib dein Passwort ein. Auf iPhone oder iPad: Teilen → Zum Home-Bildschirm, dann läuft es im Vollbild", "Password": "Passwort", "Phones and tablets need it once. A new password logs all of them out": "Handys und Tablets brauchen es einmal. Ein neues Passwort meldet alle ab", "New password": "Neues Passwort", "Choose a password": "Passwort festlegen", "Devices": "Geräte", "1 device is logged in": "1 Gerät ist angemeldet", "Log out all": "Alle abmelden", "Log out": "Abmelden", "Active now": "Gerade aktiv", "The Deck only works at home, nothing goes over the internet": "Das Deck funktioniert nur zu Hause, nichts geht übers Internet", "Allow the app in private networks when Windows asks the first time, otherwise the phone can't reach it": "Erlaube die App in privaten Netzwerken, wenn Windows das erste Mal fragt, sonst erreicht das Handy sie nicht", "Keep the screen on": "Bildschirm anlassen", "On the old phone or tablet, set Auto-Lock to Never, so the Deck stays visible": "Stell auf dem alten Handy oder Tablet die automatische Sperre auf „Nie“, damit das Deck sichtbar bleibt", "Set a password first": "Lege zuerst ein Passwort fest", "The password needs at least 4 characters": "Das Passwort braucht mindestens 4 Zeichen", "The password is too long": "Das Passwort ist zu lang", "Password saved": "Passwort gespeichert", "Change the password?": "Passwort ändern?", "All phones and tablets are logged out and need the new password.": "Alle Handys und Tablets werden abgemeldet und brauchen das neue Passwort.", "Log out all devices?": "Alle Geräte abmelden?", "They need the password again.": "Sie brauchen dann wieder das Passwort.", "The Deck settings could not be saved": "Die Deck-Einstellungen konnten nicht gespeichert werden", "Port 8778 is used by another program": "Port 8778 wird von einem anderen Programm benutzt",
};
const DE_RULES = [
  [/^Could not prepare Python\.(.*)$/, "Python konnte nicht vorbereitet werden.$1"], [/^Could not install the packages\.(.*)$/, "Die Pakete konnten nicht installiert werden.$1"],
  [/^Could not unpack Ollama\.(.*)$/, "Ollama konnte nicht entpackt werden.$1"], [/^The model could not be downloaded\.(.*)$/, "Das Modell konnte nicht geladen werden.$1"],
  [/^(\d+) devices are logged in$/, "$1 Geräte sind angemeldet"],
  [/^Your iPad sends (.+) pixels right now$/, "Dein iPad sendet gerade $1 Pixel"],
  [/^Week (\d+)$/, "KW $1"], [/^(\d+) min before$/, "$1 Min. vorher"],
  [/^(\d+) of (\d+) done today$/, "$1 von $2 heute erledigt"], [/^Synced (\d+) min ago$/, "Vor $1 Min. synchronisiert"], [/^Synced at (.+)$/, "Um $1 synchronisiert"],
  [/^iCloud answered (\d+)$/, "iCloud antwortete mit $1"], [/^iCloud did not take "(.+)" \((\d+)\)$/, "iCloud hat „$1“ nicht angenommen ($2)"], [/^Network error \((.+)\)$/, "Netzwerkfehler ($1)"],
  [/^Could not save \((.+)\)$/, "Konnte nicht speichern ($1)"],
  [/^(· )?avg (\d+) ms · jitter (\d+) ms(?: · (\d+) lost)?$/, (_, a, b, c, d) => `${a || ""}Ø ${b} ms · Schwankung ${c} ms` + (d ? ` · ${d} verloren` : "")],
  [/^(\d+) days old$/, "$1 Tage alt"], [/^(\d+) devices can connect without a code$/, "$1 Geräte können sich ohne Code verbinden"],
  [/^Could not reach the network (.+)$/, "Netzwerk nicht erreichbar $1"], [/^Could not announce this PC (.+)$/, "Konnte den PC nicht im Netzwerk anmelden $1"],
  [/^Screen capture stopped, trying again in (\d+) s$/, "Bildschirmaufnahme gestoppt, neuer Versuch in $1 s"],
  [/^Sorted (\d+) files?$/, (_, n) => `${n} ${n === "1" ? "Datei" : "Dateien"} sortiert`], [/^Put back (\d+) files?$/, (_, n) => `${n} ${n === "1" ? "Datei" : "Dateien"} zurückgelegt`],
  [/^(\d+) min ago$/, "vor $1 Min."], [/^(\d+) h ago$/, "vor $1 Std."],
  [/^(Version [\d.]+) installed$/, "$1 installiert"], [/^(Version [\d.]+) is available$/, "$1 ist verfügbar"], [/^(Version [\d.]+) is up to date$/, "$1 ist aktuell"],
  [/^Settings could not be saved (.+)$/, "Einstellungen konnten nicht gespeichert werden $1"], [/^Downloading recorder … (\d+)%$/, "Lädt den Rekorder … $1 %"], [/^Last (.+)$/, "Letzte $1"], [/^The app folder is write-protected (.+)$/, "Der App-Ordner ist schreibgeschützt $1"],
  [/^(\d+) on$/, "$1 an"], [/^(\d+) off$/, "$1 aus"], [/^(\d+) leftover$/, "$1 Reste"], [/^(\d+) of (\d+)$/, "$1 von $2"],
  [/^(\d+) turned off(?: · (\d+) leftover)?$/, (_, a, b) => `${a} ausgeschaltet` + (b ? ` · ${b} Reste` : "")],
  [/^(.+ [GM]B) of it risk-free$/, "davon $1 ohne Risiko"], [/^(.+ [GM]B) of (.+ [GM]B)$/, "$1 von $2"],
  [/^Freed (.+)$/, "$1 freigemacht"], [/^Partly failed: (.+)$/, "Teilweise fehlgeschlagen: $1"], [/^Scan done in (\d+)s$/, "Scan fertig in $1 s"],
  [/^Older than 7 days, no app needs them anymore(.*)$/, (_, a) => "Älter als 7 Tage, keine App braucht sie mehr" + a.replace("items", "Dateien")],
  [/^Leftovers from apps that crashed(.*)$/, (_, a) => "Reste von abgestürzten Apps" + a.replace("items", "Dateien")],
  [/^Clips older than 3 months(.*)$/, (_, a) => "Clips älter als 3 Monate" + a.replace("items", "Dateien")],
  [/^\.exe \/ \.msi older than 2 weeks, usually already installed(.*)$/, (_, a) => ".exe / .msi älter als 2 Wochen, meist schon installiert" + a.replace("items", "Dateien")],
  [/^Active is (\S+)\. Old: (.*)$/, (_, a, b) => `Aktiv ist ${a}. Alt: ` + b.replace("items", "Ordner")],
  [/^New length (.+)$/, "Neue Länge $1"], [/^Saving … (\d+)%$/, "Speichert … $1 %"], [/^Could not save the edit\.(.*)$/, "Schnitt konnte nicht gespeichert werden.$1"], [/^Could not remove the microphone\.(.*)$/, "Mikrofon konnte nicht entfernt werden.$1"],
  [/^Drive ([A-Z]:)$/, "Laufwerk $1"], [/^Hold (?!your )(.+) and talk\.$/, "Halte $1 und sprich."],
  [/^Hold your (\w+) mouse button and talk\.$/, (_, b) => `Halte deine ${{ back: "Zurück-Maustaste", forward: "Vorwärts-Maustaste", middle: "mittlere Maustaste" }[b] || b} und sprich.`],
  [/^Saved · ends in (.+)$/, "Gespeichert · endet auf $1"], [/^No microphone access: (.+)$/, "Kein Mikrofonzugriff: $1"], [/^Python not found (.+)$/, "Python nicht gefunden $1"],
  [/^(.+) (?:is|are) already used by another app$/, "$1 wird schon von einer anderen App benutzt"],
  [/^Recording ([\d:]+)$/, "Aufnahme $1"], [/^(\d+) clips? · (.+)$/, "$1 Clips · $2"], [/^(Clip|Recording) · (.+)$/, (_, a, b) => (a === "Clip" ? "Clip" : "Aufnahme") + " · " + b],
  [/^Screen capture stopped, retrying\.(.*)$/, "Bildschirmaufnahme gestoppt, versucht es erneut.$1"], [/^Clip could not be saved\.(.*)$/, "Clip konnte nicht gespeichert werden.$1"], [/^Recorder did not start: (.+)$/, "Rekorder ist nicht gestartet: $1"],
];
function tr(s) {
  if (LANG !== "de") return s;
  if (Object.hasOwn(DE, s)) return DE[s];
  for (const [re, to] of DE_RULES) if (re.test(s)) return s.replace(re, to);
  return s;
}
if (LANG === "de") {
  document.documentElement.lang = "de";
  // names of apps, folders and what you said are never touched
  const skip = ".raw, .ping .name, #folder-list .row, .j-line:not(.idle), #auto-list .sub, .app-ic, #p-name, #m-list, #brand, .u-notes, .d-name, script, style";
  const text = (n) => {
    const raw = n.nodeValue, t = raw.trim();
    if (!t || n.parentElement?.closest(skip) || n.parentElement?.matches("#auto-list .name")) return;
    const d = tr(t);
    if (d !== t) n.nodeValue = raw.replace(t, () => d);
  };
  const attrs = (el) => { for (const a of ["title", "placeholder"]) { const v = el.getAttribute?.(a); if (v && tr(v) !== v) el.setAttribute(a, tr(v)); } };
  const walk = (root) => {
    if (root.nodeType === 3) return text(root);
    if (root.nodeType !== 1) return;
    attrs(root);
    root.querySelectorAll("[title],[placeholder]").forEach(attrs);
    const w = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    while (w.nextNode()) text(w.currentNode);
  };
  walk(document.body);
  new MutationObserver((list) => {
    for (const m of list) {
      if (m.type === "characterData") text(m.target);
      else m.addedNodes.forEach(walk);
    }
  }).observe(document.body, { subtree: true, childList: true, characterData: true });
}
