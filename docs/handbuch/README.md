# LaserCraft – Handbuch

*[English version](../manual/README.md)*

LaserCraft bereitet Grafiken für den Laser vor und steuert ihn. Du importierst eine SVG oder ein Bild, legst fest, was mit welcher Linie passieren soll (zeichnen, füllen, schneiden, rastern), und schickst das Ergebnis an den Laser – direkt per USB oder als G-Code-Datei auf eine SD-Karte.

Dieses Handbuch führt einmal durch den ganzen Ablauf. Du brauchst dafür keine Vorkenntnisse über G-Code.

![LaserCraft nach dem Start](bilder/01-ueberblick.png)

---

## Inhalt

1. [Der Bildschirm im Überblick](#1-der-bildschirm-im-überblick)
2. [Der Ablauf in vier Schritten](#2-der-ablauf-in-vier-schritten)
3. [Gerät: den Laser einrichten](#3-gerät-den-laser-einrichten)
4. [Design: Grafik importieren und anordnen](#4-design-grafik-importieren-und-anordnen)
5. [Programm: festlegen, was der Laser tut](#5-programm-festlegen-was-der-laser-tut)
6. [Laser: verbinden, prüfen, ausführen](#6-laser-verbinden-prüfen-ausführen)
7. [Ohne Kabel: Job per SD-Karte](#7-ohne-kabel-job-per-sd-karte)
8. [Projekte speichern und öffnen](#8-projekte-speichern-und-öffnen)
9. [Panels anpassen](#9-panels-anpassen)
10. [Tastenkürzel und Maus](#10-tastenkürzel-und-maus)
11. [Sicherheit](#11-sicherheit)
12. [Wenn etwas nicht klappt](#12-wenn-etwas-nicht-klappt)

---

## 1. Der Bildschirm im Überblick

![Die Bereiche des Fensters](bilder/02-bereiche.png)

| Bereich | Wo | Wozu |
|---|---|---|
| **App-Leiste** | ganz oben, dunkel | Menüs *Datei* und *Ansicht*, die geöffneten Dokumente als Tabs, rechts *Einpassen*, Sprache und Hell/Dunkel |
| **Arbeitsbereich-Auswahl** | oben links | wechselt zwischen *Gerät*, *Design*, *Programm* und *Laser* |
| **Ribbon** | oben rechts daneben | die Werkzeuge des aktuellen Arbeitsbereichs (nur in *Programm* und *Laser*) |
| **Canvas** | die große Fläche | zeigt den Arbeitsbereich des Lasers mit Lineal, Raster und deiner Grafik |
| **Panels** | links und rechts über dem Canvas | Browser, Attribute, Operationen, Terminal und die Werkzeugkarten |
| **Statusleiste** | ganz unten | Meldungen, z. B. „Gespeichert“ oder Fehler |

Rechts unten im Canvas steht immer die Position des Mauszeigers in Millimetern (bezogen auf den Nullpunkt des Geräts).

### Mehrere Dokumente

Jedes Dokument hat einen Tab in der App-Leiste. *Datei → Neues Dokument* öffnet einen weiteren Tab. Das **×** erscheint, wenn du mit der Maus über einen Tab fährst oder er ausgewählt ist.

![Tabs in der App-Leiste|387](bilder/03-tabs.png)

---

## 2. Der Ablauf in vier Schritten

Die Arbeitsbereiche sind in der Reihenfolge angeordnet, in der du sie brauchst:

![Die Arbeitsbereich-Auswahl, aufgeklappt|435](bilder/04-arbeitsbereiche.png)

1. **Gerät** – einmalig: Welcher Laser, wie groß ist die Arbeitsfläche, wo ist der Nullpunkt?
2. **Design** – Grafik importieren, Größe und Position festlegen.
3. **Programm** – den Linien Operationen zuweisen: zeichnen, füllen, schneiden oder rastern, jeweils mit Leistung und Geschwindigkeit.
4. **Laser** – verbinden, simulieren, Rahmen fahren, ausführen. Oder: G-Code exportieren.

Klick auf die Arbeitsbereich-Auswahl oben links, um zu wechseln.

---

## 3. Gerät: den Laser einrichten

Das machst du einmal pro Laser. Die Einstellungen werden mit dem Projekt gespeichert.

![Die Gerätekarte|331](bilder/05-geraet.png)

| Feld | Bedeutung |
|---|---|
| **Profil** | Ein fertiges Profil für gängige Laser (GRBL-Diodenlaser 300 × 200 und 400, Marlin 220, Smoothieware-CO₂) oder *Benutzerdefiniert* |
| **Breite / Höhe** | Größe der Arbeitsfläche in mm. Der Canvas zeigt genau diese Fläche. |
| **Nullpunkt** | Wo der Laser seinen Ursprung (0/0) hat: *Unten links*, *Unten rechts*, *Oben links*, *Oben rechts* oder *Mitte*. Das Lineal im Canvas zählt von hier aus. |
| **G-Code-Dialekt** | *GRBL*, *Marlin* oder *Smoothieware* – steht in der Anleitung deines Lasers. Die meisten Diodenlaser verwenden GRBL. |
| **Max. Vorschub** | Die höchste Geschwindigkeit, die der Laser beim Lasern fahren kann (mm/min) |
| **Eilgang** | Geschwindigkeit für Leerfahrten ohne Laser |
| **Max. Leistung (S)** | Der S-Wert, der 100 % Laserleistung entspricht – bei GRBL meist 1000 (siehe `$30` im Terminal) |
| **Kompakter G-Code** | Lässt wiederholte Angaben weg; kleinere Dateien, gleiches Ergebnis |

> **Tipp:** Wenn du nicht weißt, welcher Wert stimmt: Profil wählen, das deinem Laser am nächsten kommt, und nur Breite und Höhe anpassen.

---

## 4. Design: Grafik importieren und anordnen

### Importieren

Zieh eine Datei auf den Canvas oder nimm *Datei → Öffnen…*. Möglich sind:

- **SVG** – Vektorgrafiken aus Inkscape, Illustrator, Affinity, Fusion usw.
- **Bilder** – PNG, JPG, PGM (für Fotos und Graustufen-Gravuren)
- **LaserCraft-Projekte** – `.lcproj`

![Leerer Canvas mit dem Hinweis zum Ablegen](bilder/06-leer.png)

#### Größe einer SVG

Manche SVGs geben ihre Größe in Pixeln oder gar nicht an. Dann fragt LaserCraft nach der **Auflösung (dpi)**, mit der die Datei angelegt wurde, und zeigt gleich, wie groß die Grafik damit wird:

- **96** – Standard (Inkscape, Browser, Affinity)
- **72** – Illustrator
- **90** – ältere Inkscape-Versionen

![Der Dialog „SVG importieren“|420](bilder/07-svg-dpi.png)

### Der Browser

Das Panel **Browser** zeigt alles, was im Dokument steckt, als Baum:

- ganz oben der Projektname,
- darunter je Import ein Knoten (der Dateiname),
- darunter die Gruppen aus der SVG und die einzelnen Formen.

Jede Zeile hat vorne ein Farbfeld (die Farbe aus der Quelldatei) und hinten ein **Auge**: ein Klick blendet die Form im Canvas aus oder wieder ein. Ein Klick auf eine Zeile wählt die Form aus, ein Klick auf einen Knoten alles darin. Mit gedrückter Umschalt- oder Cmd/Strg-Taste erweiterst du die Auswahl.

![Der Browser mit aufgeklappten Gruppen](bilder/08-browser.png)

### Auswählen, verschieben, skalieren, drehen

Im Canvas:

- **Klick** auf eine Form wählt sie aus; **Umschalt/Cmd-Klick** fügt hinzu oder nimmt weg.
- **Ziehen auf leerer Fläche** zieht ein Auswahlrechteck auf.
- **Ziehen einer ausgewählten Form** verschiebt die ganze Auswahl.
- Die **Ecken** des Auswahlrahmens skalieren, der **runde Griff** oben dreht.

![Auswahlrahmen mit Griffen](bilder/09-auswahl.png)

### Genaue Werte: das Panel Attribute

Sobald etwas ausgewählt ist, erscheint **Attribute**. Dort trägst du Werte genau ein: **X**, **Y**, **Breite**, **Höhe** (in mm), **Drehung** (°) und die **Ebene**. Darunter: **Spiegeln ↔ / ↕**, **Duplizieren** und **Löschen**.

![Das Panel Attribute|362](bilder/10-attribute.png)

> Jeder Schritt lässt sich mit **Cmd/Strg + Z** rückgängig machen.

---

## 5. Programm: festlegen, was der Laser tut

Hier entscheidest du für jede Form, *was* der Laser damit macht. Das nennt LaserCraft eine **Operation**.

![Der Arbeitsbereich Programm](bilder/11-programm.png)

### Die vier Werkzeuge

Im Ribbon oben stehen die Werkzeuge:

| Werkzeug | Was passiert | Startwerte |
|---|---|---|
| **Zeichnen** | fährt die Linien mit wenig Leistung nach – eine feine Gravurlinie | 15 %, 1500 mm/min, 1 Durchlauf |
| **Füllen** | füllt geschlossene Formen mit dicht gesetzten Linien (Flächengravur) | 30 %, 3000 mm/min |
| **Schneiden** | fährt die Linien mit voller Leistung mehrmals ab, bis das Material durch ist | 100 %, 200 mm/min, 3 Durchläufe |
| **Rastern** | graviert ein **Bild** Zeile für Zeile | 30 %, 3000 mm/min |

![Das Ribbon im Arbeitsbereich Programm|535](bilder/12-ribbon-programm.png)

### Eine Operation anlegen

1. Werkzeug im Ribbon anklicken – links öffnet sich die Karte mit seinen Einstellungen.
2. Im Canvas oder im Browser die Formen auswählen, die dazugehören. Das Feld **Auswahl** zeigt, wie viele es sind („3 Formen“). Solange nichts gewählt ist, ist das Feld blau umrandet und **OK** gesperrt.
3. Werte einstellen (siehe unten).
4. **OK** – die Operation steht jetzt in der Liste *Operationen*. **Abbrechen** verwirft sie.

![Die Karte einer neuen Operation mit Auswahl](bilder/13-operation-dialog.png)

Während die Karte offen ist, werden alle Formen, die *nicht* dazugehören, halb durchsichtig gezeigt – so siehst du sofort, was gerade gemeint ist.

### Die Einstellungen

**Für alle Werkzeuge:**

| Feld | Bedeutung |
|---|---|
| **Preset** | gespeicherte Einstellungen, z. B. „Sperrholz 3 mm schneiden“. *Speichern* legt die aktuellen Werte unter einem Namen ab, *Löschen* entfernt ein Preset. |
| **Farbe** | Farbe der Operation im Canvas und in der Liste, als `#rrggbb`. Jede neue Operation bekommt automatisch eine andere. |
| **Leistung** | Laserleistung in Prozent |
| **Geschwindigkeit** | Vorschub in mm/min |
| **Durchläufe** | wie oft der Laser die Linien abfährt |

**Zusätzlich bei Füllen:**

| Feld | Bedeutung |
|---|---|
| **Abstand** | Abstand der Fülllinien in mm (kleiner = dichter, dunkler, langsamer) |
| **Winkel** | Richtung der Fülllinien |
| **Muster** | *Linien* (immer in eine Richtung) oder *Zickzack* (hin und zurück, schneller) |

**Zusätzlich bei Rastern:**

| Feld | Bedeutung |
|---|---|
| **Abstand** | Zeilenabstand in mm |
| **Rasterung** | *Schwellwert* (schwarz/weiß ab einer **Stufe** 0–255), *Floyd-Steinberg* (Punktmuster, gut für Fotos) oder *Graustufen* (Leistung folgt der Helligkeit) |
| **Kontrast / Helligkeit** | Bildanpassung vor dem Gravieren |
| **Überlauf** | so weit fährt der Kopf über das Bild hinaus, um vor dem ersten Pixel auf Tempo zu sein |

### Die Liste der Operationen

![Das Panel Operationen|351](bilder/14-operationen.png)

Die Operationen laufen **von oben nach unten**. Faustregel: erst gravieren, zuletzt schneiden – sonst verrutscht das ausgeschnittene Teil.

- **Klick** wählt eine Operation aus.
- **Doppelklick** öffnet sie zum Ändern.
- Unten im Panel: **Nach oben**, **Nach unten**, **Operation löschen**.

Im Canvas haben die Formen jetzt die Farbe ihrer Operation. Formen ohne Operation bleiben weiß (im hellen Modus schwarz) – so siehst du, was noch fehlt.

---

## 6. Laser: verbinden, prüfen, ausführen

![Der Arbeitsbereich Laser](bilder/15-laser.png)

Im Ribbon stehen hier die Werkzeuge **Simulieren**, **Verbindung**, **Verfahren**, **Ausführen** und **Terminal**.

### Simulieren

Spielt den Job im Canvas ab, ohne Laser. Gut, um die Reihenfolge und Wege zu prüfen.

- **Start / Pause** und **Zurücksetzen** unten in der Karte
- der Balken zeigt, wie weit die Simulation ist

![Die Karte Simulieren|364](bilder/16-simulieren.png)

### Verbindung

1. Laser per USB anschließen und einschalten.
2. **Ports aktualisieren**, dann den **Port** wählen (am Mac etwas wie `/dev/cu.usbserial-…`, unter Windows `COM3` o. ä.).
3. **Baudrate** – bei GRBL fast immer 115200.
4. **Verbinden**.

Danach zeigt die Karte **Zustand** (z. B. `Idle`) und **Position** des Laserkopfs. Unten steht, was der Laser zuletzt gemeldet hat; **Trennen** beendet die Verbindung.

![Die Karte Verbindung, verbunden|340](bilder/17-verbindung.png)

### Verfahren

Den Laserkopf von Hand bewegen und den Nullpunkt setzen.

- **Schrittweite** und **Geschwindigkeit** für jeden Klick
- Pfeile: **Zurück**, **Vor**, **Links**, **Rechts**
- **Referenzfahrt** fährt die Endschalter an (wenn dein Laser welche hat), **Entsperren** hebt eine Sperre nach Alarm auf
- **Zum Nullpunkt** fährt dorthin, wo deine Grafik ihren Ursprung hat
- **Nullpunkt hier setzen** macht die aktuelle Kopfposition zum Nullpunkt – so legst du fest, wo auf dem Material gelasert wird
- **Nullpunkt zurücksetzen** hebt das wieder auf; **Nullpunkt-Versatz** zeigt, wie weit er verschoben ist

![Die Karte Verfahren|425](bilder/18-verfahren.png)

### Ausführen

![Die Karte Ausführen|470](bilder/19-ausfuehren.png)

Die Karte zeigt **Rahmen-Größe** und **Geschätzte Dauer** (z. B. „12 Min. 05 Sek.“). Dann, in dieser Reihenfolge:

1. **Rahmen** – der Kopf fährt mit ausgeschaltetem Laser einmal um die Grafik herum. So siehst du, ob sie auf dem Material sitzt.
2. **Trockenlauf** – der ganze Job, aber ohne Laser. Gleiche Wege, nichts brennt.
3. **An Laser senden** – es erscheint die Warnung „Der Laser wird feuern. Prüfe zuerst den Arbeitsbereich.“ Erst **Bestätigen: Laser auslösen** startet den Job; **Abbrechen** nimmt es zurück.

Während der Job läuft, siehst du Fortschritt, die laufende **Operation** und die **Restzeit**. **Pause** hält an (**Fortsetzen** macht weiter), **Stopp** bricht ab und schaltet den Laser aus.

### Terminal

Für Fortgeschrittene: Das Terminal zeigt im Klartext, was LaserCraft an den Laser schickt und was er antwortet. Es erscheint rechts, solange ein Gerät verbunden ist, und kann während eines Jobs offen bleiben.

Unten gibst du eigene Befehle ein (z. B. `$$` zeigt alle GRBL-Einstellungen) und schickst sie mit Enter oder **Senden**. **Leeren** löscht die Anzeige.

![Das Terminal-Panel|327](bilder/20-terminal.png)

---

## 7. Ohne Kabel: Job per SD-Karte

Viele Laser laufen auch ohne Computer, z. B. über eine SD-Karte und eine App wie MKS. Praktisch, wenn der Laser draußen oder in der Werkstatt steht.

Das Problem: Eine normale G-Code-Datei rechnet ab dem Nullpunkt des Geräts. Der Laser fährt dann erst zum Ursprung oder zur Mitte, statt dort zu lasern, wo du den Kopf hingestellt hast.

Deshalb gibt es **Datei → G-Code exportieren, Start am Laserkopf (SD-Karte)…**:

![Das Datei-Menü mit dem SD-Karten-Export|418](bilder/21-sd-export.png)

1. In LaserCraft wie gewohnt Design und Operationen anlegen.
2. *Datei → G-Code exportieren, Start am Laserkopf (SD-Karte)…* und die Datei auf die SD-Karte speichern. LaserCraft merkt sich den Ordner für das nächste Mal.
3. Am Laser den Kopf (mit der App oder von Hand) an die Stelle fahren, an der die Grafik ihren **Nullpunkt** haben soll – bei Nullpunkt *Unten links* also an die untere linke Ecke der Grafik.
4. Datei auf dem Laser starten.

Der Job beginnt genau an der Kopfposition. Am Ende stellt die Datei den normalen Nullpunkt des Lasers wieder her.

> **Normales G-Code-Exportieren** (*Datei → G-Code exportieren…*) ist für Laser, deren Nullpunkt fest ist, oder für andere Programme, die die Datei weiterverarbeiten.

---

## 8. Projekte speichern und öffnen

Im Menü **Datei**:

| Eintrag | Was passiert |
|---|---|
| **Neues Dokument** | neuer, leerer Tab |
| **Öffnen…** | SVG, Bild oder Projekt öffnen |
| **Zuletzt geöffnet** | die 10 zuletzt geöffneten oder gespeicherten Projekte; der volle Pfad steht im Tooltip. *Liste leeren* räumt auf. |
| **Projekt speichern** | speichert in die Datei, aus der das Projekt kommt (beim ersten Mal wird nach dem Ort gefragt) |
| **Projekt speichern unter…** | immer mit Nachfrage |
| **G-Code exportieren…** | Datei für den Laser |
| **G-Code exportieren, Start am Laserkopf (SD-Karte)…** | siehe [Abschnitt 7](#7-ohne-kabel-job-per-sd-karte) |
| **Leeren** | entfernt alles aus dem aktuellen Dokument |

![Das Datei-Menü mit „Zuletzt geöffnet“|655](bilder/22-datei-menue.png)

Ein Projekt (`.lcproj`) enthält Grafik, Operationen und Geräteeinstellungen. Für Öffnen, Projekt, G-Code und SD-Karte merkt sich LaserCraft jeweils einen eigenen letzten Ordner.

---

## 9. Panels anpassen

![Panel mit geöffnetem Optionsmenü|448](bilder/23-panel-menue.png)

- Der **Pfeil** im Kopf eines Panels klappt es ein und aus.
- Das **Menü (⋯)** im Kopf: *Links*, *Rechts*, *Schwebend* (frei verschiebbar), *Maximieren*, *Schließen*.
- **Ansicht** in der App-Leiste blendet geschlossene Panels wieder ein.
- **Breite:** die Innenkante einer Spalte ziehen – alle Panels der Spalte werden gleich breit.
- **Höhe:** die Lücke zwischen zwei Panels ziehen verschiebt Höhe zwischen ihnen. Doppelklick auf die Lücke: beide passen sich wieder ihrem Inhalt an.

Die Spalten scrollen nie. Reicht der Platz nicht, werden die Panels kleiner und ihr Inhalt scrollt. Kopf und Fußleiste (z. B. die Buttons unter der Operationsliste) bleiben immer sichtbar.

---

## 10. Tastenkürzel und Maus

| Aktion | Mac | Windows / Linux |
|---|---|---|
| Rückgängig | Cmd + Z | Strg + Z |
| Wiederholen | Cmd + Umschalt + Z | Strg + Umschalt + Z |
| Alles auswählen | Cmd + A | Strg + A |
| Auswahl löschen (nur in *Design*) | Entf oder ⌫ | Entf oder Rücktaste |
| Auswahl erweitern | Umschalt- oder Cmd-Klick | Umschalt- oder Strg-Klick |

| Maus | Wirkung |
|---|---|
| Mausrad / Zwei-Finger-Wischen / Pinch | zoomen, um den Mauszeiger herum |
| rechte oder mittlere Maustaste ziehen | Ansicht verschieben |
| Leertaste halten + ziehen | Ansicht verschieben |
| **Einpassen** (App-Leiste rechts) | ganze Arbeitsfläche ins Fenster |

---

## 11. Sicherheit

- **Nie unbeaufsichtigt lasern.** Holz, Pappe und Leder können brennen.
- **Schutzbrille** passend zur Wellenlänge deines Lasers tragen – auch Zuschauer.
- **Absaugung oder draußen:** Der Rauch ist gesundheitsschädlich. **Kein PVC** und keine anderen chlorhaltigen Kunststoffe lasern.
- Vor jedem Job **Rahmen** fahren und den Arbeitsbereich frei räumen.
- LaserCraft fragt vor jedem echten Lasern noch einmal nach. **Stopp** in der Karte *Ausführen* schaltet den Laser sofort ab – den Not-Aus am Gerät ersetzt das nicht.

---

## 12. Wenn etwas nicht klappt

| Problem | Lösung |
|---|---|
| **„Kein Port gefunden“** | Laser eingeschaltet? USB-Kabel ein Datenkabel? **Ports aktualisieren**. Unter Windows evtl. den CH340-Treiber installieren. |
| **Verbunden, aber Zustand `Alarm`** | Bei *Verfahren* **Entsperren** oder **Referenzfahrt**. |
| **Grafik ist viel zu groß oder klein** | Beim Import die richtige **Auflösung (dpi)** wählen, oder in *Attribute* Breite/Höhe eintragen. |
| **Laser fährt, brennt aber nicht** | War es ein *Trockenlauf* oder *Rahmen*? Sonst **Max. Leistung (S)** in *Gerät* prüfen – sie muss zu `$30` passen. |
| **Laser lasert an der falschen Stelle** | **Nullpunkt** in *Gerät* prüfen; bei SD-Karte den Export *Start am Laserkopf* verwenden. |
| **OK in der Operation ist grau** | Erst Formen auswählen – bei *Rastern* muss es ein Bild sein, bei den anderen Werkzeugen Vektorformen. |
| **Zuletzt geöffnet: „Datei nicht gefunden“** | Das Projekt wurde verschoben oder gelöscht; der Eintrag verschwindet aus der Liste. |
| **macOS: „App kann nicht geöffnet werden“** | Systemeinstellungen → Datenschutz & Sicherheit → *Trotzdem öffnen*. |
| **Windows: SmartScreen-Warnung** | *Weitere Informationen* → *Trotzdem ausführen*. |
| **Windows: „VCRUNTIME140.dll fehlt“** | Die Visual-C++-Laufzeit fehlt (kommt nur auf ganz frischen Systemen vor). Das offizielle **Microsoft Visual C++ Redistributable (x64)** von der Microsoft-Website installieren, dann startet LaserCraft. Windows Update hält die Laufzeit danach aktuell. |
