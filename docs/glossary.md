# Glossary: the user interface in English

- Module: `rawstride` (the texts the user sees), with the property names of `rawstride-metadata`
- Question: which English word replaces each Swedish UI term, so that English can become the
  interface's base language (owner, 2026-11-13) and every later task translates the same way.
- Status: **approved by the owner (2026-11-13)**, with G1–G8 (§8) as proposed. English is the
  interface's base language (GUI_REQUIREMENTS GR14); Swedish texts are translated with these terms.
- Kept up to date: a task that adds a UI term not listed here adds it to this file
  (`docs/tasks/README.md`, rule 13).
- Source: every string literal in the non-test code of `crates/pw-loupe/src/` (commit `76f99f2`),
  about 300 user-visible texts; IPTC names from `pw-metadata`'s property table, checked against
  IPTC Photo Metadata Standard 2025.1 (`D:\PhotoWorkflowData\references\`).

This lists **terms**, not every sentence. Task B translates the sentences with these terms; whole
sentences stay whole (rule 13).

## 1. IPTC and other metadata properties

English mode already shows IPTC's name from the property table (`property_label`,
`Language::En`, ADR 0007 §17.1). The column "Proposed label" is what the UI should show (G1).

| Property | Swedish (D11) | IPTC 2025.1 official name | Proposed label |
|---|---|---|---|
| `dc:title` | Titel | Title | Title |
| `photoshop:Headline` | Rubrik | Headline | Headline |
| `dc:description` | Beskrivning | Description | Description |
| `Iptc4xmpCore:AltTextAccessibility` | Alternativtext | Alt Text (Accessibility) | Alt Text (Accessibility) |
| `Iptc4xmpCore:ExtDescrAccessibility` | – | Extended Description (Accessibility) | Extended Description (Accessibility) (T123) |
| `dc:subject` | Nyckelord | Keywords | Keywords |
| `dc:creator` | Fotograf | Creator | Creator |
| `photoshop:AuthorsPosition` | Yrkestitel | Creator's jobtitle | Creator's jobtitle |
| `Iptc4xmpCore:CreatorContactInfo` | Kontaktuppgifter | Creator's Contact Info | Creator's Contact Info |
| `…:CiAdrExtadr` | – | Address | Address (T123) |
| `…:CiAdrCity` | – | City | City (T123; under Creator's Contact Info) |
| `…:CiAdrRegion` | – | State/Province | State/Province (T123) |
| `…:CiAdrPcode` | – | Postal Code | Postal Code (T123) |
| `…:CiAdrCtry` | – | Country | Country (T123; under Creator's Contact Info) |
| `…:CiEmailWork` | E-post | Email address(es) | Email (G1) |
| `…:CiTelWork` | Telefon | Phone number(s) | Phone (G1) |
| `…:CiUrlWork` | Webb | Web URL(s) | Web URL (G1) |
| `dc:rights` | Copyright | Copyright Notice | Copyright Notice |
| `photoshop:Credit` | Credit | Credit Line | Credit Line |
| `photoshop:Source` | Källa | Source (Supply Chain) | Source (Supply Chain) |
| `xmpRights:UsageTerms` | Användarvillkor | Rights Usage Terms | Rights Usage Terms |
| `xmpRights:WebStatement` | Webbadress för rättigheter | Web Statement of Rights | Web Statement of Rights |
| `photoshop:DateCreated` | Skapad | Date Created | Date Created |
| `Iptc4xmpCore:Location` | Plats | Sublocation (legacy) | Sublocation (G1) |
| `photoshop:City` | Stad | City (legacy) | City (G1) |
| `photoshop:State` | Län/delstat | Province or State (legacy) | Province or State (G1) |
| `photoshop:Country` | Land | Country (legacy) | Country (G1) |
| `Iptc4xmpCore:CountryCode` | Landskod | Country Code (legacy) | Country Code (G1) |
| `photoshop:Instructions` | Instruktioner | Instructions | Instructions |
| `photoshop:TransmissionReference` | Jobb-id | Job Id | Job Id |
| `Iptc4xmpCore:SubjectCode` | – | Subject Code (legacy) | Subject Code (G1; T123) |
| `Iptc4xmpCore:Scene` | – | Scene Code | Scene Code (T123) |
| `photoshop:CaptionWriter` | Beskrivningens författare | Description Writer | Description Writer |
| `xmp:Rating` | Betyg | Image Rating | Rating (G1) |
| `Iptc4xmpExt:LocationCreated` | Plats där bilden togs | Location Created | Location Created |
| `Iptc4xmpExt:LocationShown` | Plats som visas | Location Shown in the Image | Location Shown in the Image |
| `…:Sublocation` | – | Sublocation | Sublocation (T136; in a Location Created or Location Shown entry) |
| `…:City` | – | City | City (T136; in a location entry) |
| `…:ProvinceState` | – | Province or State | Province or State (T136; in a location entry) |
| `…:CountryName` | – | Country Name | Country Name (T136) |
| `…:CountryCode` (location) | – | Country ISO-Code | Country ISO-Code (T136) |
| `…:WorldRegion` | – | World Region | World Region (T136) |
| `…:LocationId` | – | Location Identifier | Location Identifier (T136; its URIs on one line separated by commas) |
| `plus:ImageCreator` | Bildskapare | Image Creator | Image Creator |
| `plus:CopyrightOwner` | Upphovsrättsinnehavare | Copyright Owner | Copyright Owner |
| `plus:Licensor` | Licensgivare | Licensor | Licensor |
| `Iptc4xmpExt:Genre` | – | Genre | Genre (T139; a list of CV terms in Assignment) |
| `…:CvTermName`, `…:CvTermId`, `…:CvId` | – | CV-Term name, CV-Term ID, CV-Term CV ID | the same (T139; in a Genre entry; IPTC's table writes "name" in lower case) |
| `plus:ImageSupplier` | – | Image Supplier | Image Supplier (T139) |
| `plus:ImageCreatorName`, `…ID`; `plus:CopyrightOwnerName`, `…ID`; `plus:ImageSupplierName`, `…ID` | – | Image Creator Name, Image Creator ID; Copyright Owner Name, Copyright Owner ID; Image Supplier Name, Image Supplier ID | the same (T139; in an entry of the list) |
| `plus:LicensorName`, `…ID`, `…Email`, `…URL`, `…Telephone1`, `…TelephoneType1`, `…Telephone2`, `…TelephoneType2` | – | Licensor Name, Licensor ID, Licensor Email, Licensor URL, Licensor Telephone 1, Licensor Telephone Type 1, Licensor Telephone 2, Licensor Telephone Type 2 | the same (T139; in a Licensor entry) |
| `plus:LicensorStreetAddress`, `…ExtendedAddress`, `…City`, `…Region`, `…PostalCode`, `…Country` | – | Licensor Address, Licensor Adress Detail, Licensor City, Licensor State or Province, Licensor Postal Code, Licensor Country | the same (T139; under "Address" in a Licensor entry; "Adress" is the spelling of IPTC's table) |
| `Iptc4xmpExt:PersonInImage` | Person i bilden | Person Shown in the Image | Person Shown in the Image |
| `Iptc4xmpExt:PersonInImageWDetails` | – | Person Shown in the Image with Details | the same (T143; a list in Content after Person Shown) |
| `…:PersonName`, `…:PersonId`, `…:PersonDescription` | – | Name, Identifier, Description | the same (T143; in a Person Shown with Details entry; its Characteristics are not shown and kept) |
| `Iptc4xmpExt:ProductInImage` | – | Product Shown in the Image | the same (T143; a list in Content) |
| `…:ProductName`, `…:ProductGTIN`, `…:ProductId`, `…:ProductDescription` | – | Name, GTIN, Identifier, Description | the same (T143; in a Product Shown entry) |
| `Iptc4xmpExt:ArtworkOrObject` | – | Artwork or Object in the Image | the same (T143; a list in Content) |
| `…:AOTitle`, `…:AOCreator`, `…:AODateCreated`, `…:AOSource`, `…:AOSourceInvNo`, `…:AOCopyrightNotice` | – | Title, Creator, Date Created, Source, Source Inventory Number, Copyright Notice | the same (T143; open in an Artwork or Object entry) |
| `…:AOCircaDateCreated`, `…:AOStylePeriod`, `…:AOContentDescription`, `…:AOContributionDescription`, `…:AOPhysicalDescription`, `…:AOCreatorId`, `…:AOCurrentCopyrightOwnerName`, `…Id`, `…:AOCurrentLicensorName`, `…Id`, `…:AOSourceInvURL` | – | Circa Date Created, Style Period, Content Description, Contribution Description, Physical Description, Creator ID, Current Copyright Owner Name, Current Copyright Owner ID, Current Licensor Name, Current Licensor ID, Source Inventory URL | the same (T143; under "More" in an Artwork or Object entry) |
| `Iptc4xmpExt:Contributor` | – | Contributor | the same (T143; a list at the end of Creator and Rights) |
| `…:Name`, `…:Role`, `xmp:Identifier` | – | Name, Role, Identifier | the same (T143; in a Contributor entry) |
| `Iptc4xmpExt:AboutCvTerm` | – | CV-Term About Image | the same (T143; a list in Assignment right after Genre, with Genre's three sub-fields) |
| `Iptc4xmpExt:RegistryId` | – | Image Registry Entry | the same (T143; a list at the end of Assignment) |
| `…:RegOrgId`, `…:RegItemId`, `…:RegEntryRole` | – | Organisation Id, Item Id, Role | the same (T143; in an Image Registry Entry; IPTC's names, U11c-Q1; the warning of T117 keeps "item ID" and "organization ID") |
| `Iptc4xmpExt:OrganisationInImageName` | – | Name of Organisation Featured in the Image | Name of Organisation Featured in the Image (T123) |
| `Iptc4xmpExt:OrganisationInImageCode` | – | Code of Organisation Featured in the Image | Code of Organisation Featured in the Image (T123) |
| `Iptc4xmpExt:Event` | Händelse | Event Name | Event Name |
| `Iptc4xmpExt:DigitalSourceType` | Digital källtyp | Digital Source Type | Digital Source Type |
| `xmp:Label` | Etikett | – (not IPTC; XMP Basic "Label") | Label |
| `xmpRights:Marked` | Upphovsrättsskyddad | – (not IPTC; XMP Rights "Marked") | Copyrighted (G2) |
| `photoshop:Urgency` | Prioritet | – (deprecated; IIM 2:10 "Urgency") | Urgency |
| `photoshop:Category` | Kategori | – (deprecated; IIM 2:15 "Category") | Category |
| `photoshop:SupplementalCategories` | Tilläggskategorier | – (deprecated; IIM 2:20 "Supplemental Category") | Supplemental Categories |

Every other property already uses IPTC's English name in both languages.

## 2. Ratings, labels, marking and filters

| Swedish | English | Note |
|---|---|---|
| betyg, Betyg: … | rating, Rating: … | |
| 1 stjärna / {n} stjärnor | 1 star / {n} stars | singular/plural in one function (rule 13) |
| Inga stjärnor | No stars | menu item |
| Ej betygsatt | Unrated | |
| Avvisa / Avvisad / Avvisade | Reject / Rejected / Rejected | rating −1 (G3) |
| Alla betyg | All ratings | |
| Alla utom avvisade | All but rejected | |
| etikett / Ingen etikett / Alla etiketter / {n} etiketter | label / No label / All labels / {n} labels | |
| Röd, Gul, Grön, Blå, Lila | Red, Yellow, Green, Blue, Purple | the stored `xmp:Label` values are already these English words |
| markera, markerad, Markera alla, Avmarkera | mark, marked, Mark All, Unmark All | the set chosen with the mouse/keys (G4) |
| vald (Ingen bild vald) | selected (No image selected) | the current image (G4) |
| Bara markerade | Marked only | |
| Filter, Visa alla | Filter, Show All | |
| – | Reading metadata {done} of {total} … / 1 image could not be read / {count} images could not be read | search progress and read failures (ADR 0022 S3-Q4, S3-Q5); added by T341 |
| – | Filter, Add Condition, Remove, Clear, OK, Cancel, No conditions: every image is shown., No values in the folder, contains, is, is not, is one of, ≥, ≤, between, is empty, {low} and {high}, 1/250, 2.8, 35, 1600, YYYY-MM-DD, Enter a value, Pick at least one value, Enter a number, Enter a date as YYYY-MM-DD, Filter…, Filter: 1 condition, Filter: {n} conditions, {value} ({count}), RAW, JPEG, TIFF, DNG | Filter window, input hints, validation, counts, command bar button and file type choices (ADR 0022 §3.3). Added by T343. |
| – | Capture Date, Exif, IPTC | The filter's date field and field list headings (ADR 0022 S4-Q3, S4-Q4). File Name and File Type use the sort labels below, File uses the menu title in §3, other Exif field names use the Info terms in §4 and IPTC field labels use §1. Added by T343. |
| – | Sort By, Sort: {key}; File Name, Capture Time, Modified, File Type, Rating; Ascending / Descending (↑ / ↓) | the sort order in View and the command bar (ADR 0017 U14-Q1, U14-Q7); added by T138 |
| – | Sorting by capture time: {i} of {n} | the status bar while a tab's capture times are read (U14-Q4); added by T138 |

## 3. Window, menus and commands

| Swedish | English | Note |
|---|---|---|
| Arkiv, Redigera, Bild, Visa | File, Edit, Image, View | menu titles (Windows convention) |
| Öppna mapp… / Importera… / Stäng flik / Inställningar… / Avsluta | Open Folder… / Import… / Close Tab / Settings… / Exit | |
| – | Help; About RawStride… | the last menu and its last item, which opens the window "About RawStride" (ADR 0031 RL-Q9); added by T225 |
| – | Check for Updates…; Check for updates at startup; Release Page | the Help menu's first item and its window, the General page's setting (off), and the link in the window and in the status bar's line "RawStride {version} is available." (ADR 0031 UC-Q2, UC-Q7); added by T432 |
| Nästa flik / Föregående flik | Next Tab / Previous Tab | |
| – | Search | the command bar's search box's hint text and the key action Ctrl+F (ADR 0022 S3-Q1, S3-Q2); added by T342. Also the hint of the All Camera Data section's search box (ADR 0023 A2-Q2), added by T370. |
| – | Filter… | the View ▸ Filter menu item and the key action Ctrl+Shift+F (ADR 0022 S4-Q2), added by T344 |
| – | Contact Sheet; Map | the command bar's view switch. Map also names the View menu's check item and the shortcut in Settings (T577, ADR 0028 L3) |
| – | Show All; Show all places on the map; +; −; Zoom in; Zoom out | the Map view's framing and zoom buttons and their hover texts (ADR 0028 L3, T576) |
| – | No images with a position; Show only images without a position; {with} with a position · {without} without; Reading positions {done} of {total} …; Has a position; No position; Click on the map where {name} was taken. Press Esc to cancel. | the Map view's empty state, filmstrip filter, position counts, progress and position labels (ADR 0028 L3, T576), and the line at the top of the map while Set on Map… places an image, {name} its file name (ADR 0028 L5-Q5, T595): a click on the map sets its position; Escape, another tab, another image, **T** or the preview ends it without a write |
| – | Show only images in the map area; No images in the map area | the second check box under the Map view's filmstrip, beside Show only images without a position (ADR 0028 L3-Q19, T661), and the text in the filmstrip's place when none is left. The map area is the part of the world that the map shows now: ticked, the filmstrip holds only the images whose place is in it, its edges included, and follows when the map is moved, zoomed or resized. It acts on the filmstrip only and is unticked from the start; ticking one of the two boxes unticks the other |
| – | Map tiles could not be fetched; Open OpenStreetMap's copyright page | the street map in the Map view (ADR 0028 L9): the line in the map's bottom left corner while map tiles cannot be fetched and a tile is missing (L9-Q8; no dialog, the built-in map shows where a tile is missing), and the hover of the attribution in the bottom right corner of the Map view and the small map, a link to OpenStreetMap's copyright page while the tile address is OpenStreetMap's (L9-Q9); added by T590 |
| – | Set Position for Marked; Set the position of {n} images?; {name} already has a position. Replace it?; {k} of the {n} images already have another position.; Set Position; Replace; Metadata is being written. Try again when it is done. | the item of the Map view's right-click menu off a pin, also the first item of the short menu that a right-click on a pin or a cluster can open (ADR 0028 L5-Q4, T660; see Mark Images Here). It acts on the marked images shown in the tab or, when none is marked, on the current image, which it does not mark. Also its question (ADR 0028 L5, T593): the question for several images or one image without another position, the line when some already have another position (with the editor's Leave their positions as they are, ticked), the Replace question for one image with another position, the two confirm buttons, and the status line while a write or batch runs; "1 image", "1 of the 3 images already has" and "1 of the 1 image already has" in the singular |
| – | Mark Images Here | the second item of the Map view's short right-click menu, after Set Position for Marked (ADR 0028 L5-Q4, T660). The short menu opens on a pin or a cluster when at least one marked image or, when none is marked, the current image is not in it, and leaves the marking and the current image as they are. Mark Images Here marks the images of the pin or cluster as a click on it does. |
| – | Remove Position; Remove the position of {n} images?; The camera's position is shown again for {k} of them.; None of these images has an added position. | the last item of the map strip's right-click menu, which a right-click on a pin or a cluster in the Map view also opens after marking its images when all the marked images or, when none is marked, the current image are in it (otherwise the short menu opens; see Mark Images Here), and the Location section's button (ADR 0028 L5, L5-Q4, L5-Q6, T594): it removes an added position (from XMP or Location Created) from the marked images, else the current one, never the camera's. The question is asked always, also for one image ("1 image" in the singular), after the positions are read (meanwhile "Reading positions: {read} of {total} images" and Cancel); its line names the images that show the camera's position again, and the images left out as Set Position for Marked's does. The status line says "None of these images has an added position." when no image has one. The contact sheet's and the preview's right-click menus do not have the item. |
| Bibliotek, Uppgifter, Inspektör | Library, Tasks, Inspector | column titles |
| Sidokolumner, Vänster kolumn | Side Columns, Left Column | |
| Fäll ihop kolumnen / Visa kolumnen | Collapse Column / Show Column | |
| Helskärm | Full Screen | |
| – | Buttons on Thumbnails | the View menu's check item after Full Screen, on by default, and the four buttons on a thumbnail in the contact sheet it shows (Rotate Left, Rotate Right, Metadata…, Preview; ADR 0017 §2.8); added by T245 |
| – | Edit Marks on Thumbnails | the View menu's check item for the edit marks in the contact sheet and filmstrip, on by default. Tooltips are "Edited: an edit file lies beside the image.", "Exported: an export of the image was found.", "Edited and exported.", and "Edited and exported; the export is older than the edit." (ADR 0029 §2.3.1), added by T415 |
| – | Edits | the inspector section after Info when an editor profile is active. Its lines are "Edit file: {name}, changed {time}", "Edit file: {name}", "Export: {name}, changed {time}", "Export: {name}", "The export is older than the edit.", and "No edit file or export found." (ADR 0029 §2.3.1, P-Q24), added by T416 |
| – | Show Export | the check item in the preview's right-click menu ▸ View (Shift+R), available in the preview only. It displays the image's export in place of the original and uses the first program's export when there are several. Ratings, labels, the inspector and Delete still act on the original. The check state resets between sessions (ADR 0029 §2.3.2, P-Q30), added by T419. The status texts added by T421 are "Export: {name} ({program})" and "No export of this image; the original is shown." |
| – | Show Exports as Own Images | the View menu's check item, off by default. When on, an export found by a profile in the image's folder appears in a cell of its own. When off, it is shown under its original (ADR 0029 §2.3.2, P-Q28), added by T419 |
| – | Show Exports on Thumbnails | the View menu's check item, on by default: while a profile is active and Show Exports as Own Images is off, an original's thumbnail in the contact sheet and the filmstrip shows its confirmed export (the export's `xmpMM:PreservedFileName` names the original); the preview shows the original until Show Export (ADR 0030 §5.9, K-Q141), added by T571 |
| – | The original was rotated. The thumbnail shows its export {export_name}, which is not rotated. / {count} originals were rotated. Their thumbnails show their exports, which are not rotated. | status texts after a turn in the contact sheet when one or more turned originals show their exports on their thumbnails (ADR 0030 K-Q147), added by T574 |
| Tema, Mörkt, Ljust | Theme, Dark, Light | |
| Tom (flik) | Empty | |
| Läge: RAW / JPEG | Mode: RAW / JPEG | |
| Storlek | Size | thumbnail size |
| mapp | folder | |
| – | Folders, Favorites, Recent | the Library's sections in the left column (ADR 0017 U4-Q7); added by T135. Each section has a band with "+" to expand or "−" to collapse it. Folders and Recent have a "…" menu (U17-Q1, U17-Q2, T361). The inspector and preview column use the same band without the "…" menu (U17-Q10, T363). |
| – | Add to Favorites / Remove from Favorites / Clear Recent Folders | the right-click menus of a folder in the tree, a folder tab, a favorite and the Recent section, and the File menu item (U4-Q3, U4-Q4); added by T135. Clear Recent Folders is also on the Recent band's "…" menu (U17-Q2, T361). A recent folder's right-click menu includes Add to Favorites (U17-Q9, T363). |
| – | Refresh | the Folders band's "…" menu item that reads the drives again (U17-Q2, T361). F5 over the left column also reads the drives again. F5 elsewhere is Reload Folder (U4-Q1, T135). |
| – | Rename Folder… | File and the right-click menus of a folder, folder tab, favorite, recent folder or connected catalog folder (ADR 0035 FO-Q1, FO-Q26, T638) |
| – | Rename Folder / New name / Rename | the window, field and button for changing a folder's name (FO-Q3, T638) |
| – | Move to {name} | the line beside the pointer during a folder drag, using the destination row’s name. A changed or missing destination gives “The destination folder changed.” or “No destination folder is under the pointer.” (ADR 0035 FO-Q17, T643) |
| – | Move Folder To… | File and the right-click menus of a folder, folder tab, favorite, recent folder or connected catalog folder. A destination reached through a link is disabled with “This folder is reached through a link.” (ADR 0035 FO-Q1, FO-Q26, FO-Q37, T642) |
| – | Move Folder / Choose Folder… / Choose a Destination Folder / Move | the window for choosing a destination, its folder dialog button, the dialog title and the confirmation button (ADR 0035 FO-Q4, FO-Q34, T640) |
| – | Delete Folder… / Delete Folder | the command that moves a whole folder to the Recycle Bin, in File and the right-click menus of a folder, folder tab, favorite, recent folder or connected catalog folder, and the title of its window (ADR 0035 §2.10, FO-Q39, T648, T649); the buttons are "Delete" and "Cancel" |
| – | other files; subfolders; links (junctions or symbolic links) | what the question of Delete Folder counts besides images: files that are not images, folders at every depth, and links, which go along without being followed (ADR 0035 FO-Q40, T648) |
| – | only in the cloud; deleted only in part; no longer in the folder | the texts of Delete Folder (ADR 0035 FO-Q45, FO-Q49, T648): a file that is not downloaded; a folder that lost some of what it held; and the items it lost, never said to be in the Recycle Bin when that is not known |
| – | while a folder is being deleted; is being deleted | the texts that refuse a command or an import during Delete Folder, where a rename or a move says "renamed or moved" (ADR 0035 FO-Q50, T649) |
| – | was not deleted: …; was deleted, but … | Delete Folder stopped before anything was sent (the contents could not be counted, a file is still being read, the folder is still watched), and a folder that is deleted while the catalog or the lists of folders could not follow (ADR 0035 §2.10, T649) |
| – | Reload Folder | the File menu item and F5 elsewhere than over the left column: the active tab's folder listed and read again (ADR 0026 F1); added by T241 |
| – | {letter}: (no disk) | an empty card reader or DVD drive in the folder tree (U4-Q1); added by T135 |
| – | Folder not found | the hover text of a favorite or recent folder that no longer exists, and an expand that fails because the folder is gone; added by T135 |
| – | No tasks, Stop, ×, Errors ({n}), Clear | the Tasks area under the Library (ADR 0017 U5-Q1–U5-Q5): the line with nothing to show (the text is still "No tasks in progress."), the running import's button, the finished import's button (hover "Remove this line"), the error list's heading and its button; added by T140 |
| – | {source} → {destination}; Importing {i} of {n}: {file}; Import done: {n} files, {f} failed / Import cancelled: {n} files, {f} failed | the import's row in the Tasks area (U5-Q2; hover "Show the import window"); without failures "Import done: {n} files" as before; added by T140 |
| – | Writing ratings: {n}; Writing rotations: {n}; Saving metadata: {i} of {n}; Saving metadata | the pending writes in the Tasks area: rating writes, rotation writes, "Apply to All Marked" and the metadata window's own write (U5-Q4); added by T140; changed by T239 |
| – | Recycle Bin | Windows' own name, not translated by RawStride (ADR 0018); added by T187 |
| – | Delete to Recycle Bin | the menu item (key Delete) and the title of its confirmation (ADR 0018 B4, T189); added by T187 |
| – | Delete Rejected Images | the menu item that deletes the rejected images of the active tab's folder (ADR 0018 B5, T190); added by T187 |
| – | RAW+JPEG pair | an image's RAW and JPEG files of the same name, deleted together (ADR 0018 B-Q3); added by T187 |
| – | Adjust Capture Time…; shift; known time; time zone; Reading capture times: {i} of {n}; Unknown camera; (no serial number); RAW+JPEG partner; the metadata tool | the Image menu's command that corrects the capture time (ADR 0020, C-Q13) and its window's terms: a shift in days, hours, minutes and seconds (`+1 h 30 min`), or one computed from a known time of the current image; an optional time zone `+hh:mm`; the cameras listed by make and model, with the serial number only when one model has several, "(no serial number)" for the images of such a model without one, "Unknown camera" without make and model; a RAW+JPEG partner is the other file of a RAW+JPEG pair; "the metadata tool" is the word the texts use for the program that writes metadata, never its name; added by T385 |
| – | Match GPX Track…; The {n} marked; All {n} shown; Reading metadata: {read} of {total} | the Edit menu's command for giving images positions from GPX tracks (ADR 0028 L7) and its window "Match GPX Track": the choice between the marked images and all images the tab shows, or only their number ("{n} images") when none is marked; how many of the chosen images' metadata has been read; under it the images that are skipped, each reason with its number, and "{n} images already have a position."; "Match GPX Track could not be opened: {reason}" is the status line's text when the window cannot start; added by T679 |
| – | GPX files; Add…; Choose GPX Files; Remove; Reading…; {name} (in {folder}); 1 track; {n} tracks; {date} {time}–{time} (UTC+02:00); {n} points skipped; No track is chosen; Calculating… | the GPX files in the window "Match GPX Track" (ADR 0028 L7, L7-Q25, L7-Q26): Add… opens the file dialog "Choose GPX Files"; each file has a row with its name, with its folder's name when two files have the same name, Remove, which takes it away from the window only, and "Reading…", what is in it ("2 tracks, 2026-07-15 08:12–16:47 (UTC+02:00), 3 points skipped") or why it cannot be used. The times are in the computer's zone as on that date, both with date and offset when these differ, and "(UTC)" when the zone cannot be had. "No track is chosen" when no file can be used, "Calculating…" while files are read. The reasons: "The file could not be read: {reason}", "The file is larger than 100 MB.", "The file is damaged or incomplete.", "The file is not a GPX file.", "The file has no recorded track.", "The file has no track point with a usable time and position ({n} points skipped)."; added by T680 |
| – | Time zone for the {n} images without one (empty: this computer's); Longest gap in the track; {n} min; Leave images that have a position as they are; Include altitude; {n} images get a position.; Write {n} Images | the choices and the counts in the window "Match GPX Track" (ADR 0028 L7, L7-Q27–L7-Q29). The time zone's field is shown only when some chosen image has a capture time but no time zone of its own; the zone in use is also that of the GPX files' times. The longest gap is the time between two points of a track up to which images between them get a position, 1 to 1,440 minutes. The counts, each only when not 0 and with its own form for one image: "{n} images get a position." (in its place "No track is chosen" or "Calculating…"), "{n} of them have a position that is replaced.", "{n} images were taken in the hour of a clock change: check them on the map (yellow).", the images skipped and those that already have a position, "{n} images are outside the track.", "{n} images are in too long a gap in the track.", "{n} images have no capture time.", "{n} images have a time zone that cannot be used." The button "Write {n} Images" is "Write 1 Image" for one, and "Write Images" when there is none and until every chosen image has been read; added by T681 |
| – | {n} images skipped: other RAW files have the same names and share their sidecars.; {n} images skipped: their folders could not be read.; {n} images were not reached when positions were written, and are unchanged.; {file}: the position may or may not have been written. | images that get no position from a GPX track (ADR 0028 L7, L7-Q38, L7-Q40, L7-Q44). The first two are lines among the counts in the window "Match GPX Track": RAW files of one name and different types in one folder share one sidecar, so none of them is written; in a catalog tab the other file is looked for on the disk, and when the folder cannot be read its RAW files are skipped. The last two stand in the message box when the program is closed while positions are written: "not reached" is an image whose turn had not come, always the last line, and the other an image whose write has not answered. The lines with a number have their own form for one image; added by T686 |
| – | Writing positions: {answered} of {total}; Stopping…; Writing positions: stopping… | the writing of positions from a GPX track (ADR 0028 L7, L7-Q42, L7-Q46), started with "Write {n} Images" in the window "Match GPX Track", which then closes. "Writing positions: 12 of 82" is a row in Tasks, with a bar and Stop, and stands in the status line of the contact sheet, the map and the preview. After Stop the row is only "Stopping…" and the status line says "Writing positions: stopping…", without numbers, until the writes already sent have answered. When the writing cannot start, the window stays and says why above its buttons (L7-Q47). "{file}: the position may or may not have been written." stands in Tasks' error list too; added by T687 |
| – | Positions Written; {n} images got a position.; {n} images kept the position they had.; {n} images were left out: their position was being changed in the metadata window.; {n} images were not reached, and are unchanged.; {n} images failed:; and {n} more; {n} of them are not shown in the tab now and will not be marked.; {n} of them are not shown in the filmstrip.; {n} of them may have got the position and will not be marked.; Mark Written Images; The writing of positions has ended. The summary is shown in the tab it was started from. | the summary window "Positions Written", shown when the writing of positions from a GPX track has ended, also after Stop and when all went well (ADR 0028 L7, L7-Q49, L7-Q51, L7-Q52). A line is there only when its number is not 0; the five numbers of what happened, without the lines that begin "{n} of them", add up to the images of the writing. At most 200 failed images are named, in the error colour, and "and {n} more" counts the others. "may have got the position" is said of failed images whose file was written or whose write never answered. It is shown in the tab the writing was started in; while another tab is the active one the status line says so, and when the tab is closed the window is shown at once; added by T688. "Mark Written Images" is there when an image got a position: it marks exactly those of them that the tab shows, instead of the images marked before, makes the first one current and closes the window and the preview, so that Remove Position can take the positions away again (L7-Q1). It is greyed when the tab is closed, while the tab's list waits for ratings, metadata or a search's answer, and when none of them is shown. "not shown in the tab now" counts those that a filter hides or that were moved or deleted; "not shown in the filmstrip" those that a box under the map hides, which are marked all the same (L7-Q50); added by T689 |
| – | the map in the window "Match GPX Track" | a map of the window's own (ADR 0028 L7, L7-Q31–L7-Q34), there while a GPX file with a track is in it: each track is a red line, broken where two points are further apart than the longest gap, and a dot where it has no length on the screen. It shows all of the track, beside the map's buttons (L7-Q36), until it is moved or zoomed; "Show All" goes back to that. It never changes the Map view's map. Its texts are the Map view's: "+", "−", "Show All", and with the street map the attribution's link and "Map tiles could not be fetched"; added by T682. Over the line is a pin for each image that gets a position, at that position, or one with their number for several that are close, as in the Map view; a pin is yellow when one of its images was taken in the hour of a clock change (L7-Q31), otherwise plain. The pins show nothing of the tab's marked or current images and take no input; added by T683 |
| – | Forwards; Backwards | the directions of a shift in Adjust Capture Time (ADR 0020 C5-Q12); added by T388 |
| – | Try Again; Capture Times Changed; Changing capture times {i} of {n} … | the end of an Adjust Capture Time batch (ADR 0020 C5-Q6, C5-Q9, C5-Q10, C5-Q12): "Try Again" in the summary window "Capture Times Changed" sends only the images that failed with an error once more, with the change they were sent with; the status line shows the batch's progress while it runs; added by T389 |
| – | Delete | the confirmation's button that deletes (ADR 0018); its other button is "Cancel" (§6); added by T187 |
| – | The image is not shown in the filmstrip.; 1 of the {n} images is not shown in the filmstrip.; {k} of the {n} images are not shown in the filmstrip.; None of the {n} images is shown in the filmstrip. | the line under the delete confirmation's question when a box under the Map view's filmstrip hides images the delete takes; not for Delete Rejected Images (ADR 0018 B-Q19); added by T662 |
| – | Open in {name} | the Image menu's item per program in the list of external programs, opening the chosen images in that program (ADR 0019 §2.3, E-Q3); added by T201 |
| – | Open in Another Program… | the Image menu's item while no external program is set up (ADR 0019); added by T201 |
| – | Waiting for writes … | the status line while "Open in {name}" waits for the images' rating or metadata writes (ADR 0019 §2.4, E-Q6); added by T201 |
| – | Open | the button of the question asked before more than 100 images are opened in a program (ADR 0019 E-Q8); its other button is "Cancel" (§6); added by T201 |
| – | command line | the program's path and the images' paths it is started with; Windows' own limit is 32 767 characters, and "Open in {name}" says so when the images do not fit ("… the command line would be longer than Windows allows.", ADR 0019); added by T201 |
| – | Show in File Explorer | the Image menu's item, no key, opening the current image's folder in File Explorer with the file selected (ADR 0019 E3, E-Q11); it uses Windows' program's name, "File Explorer" (§5; owner, 2026-11-19, ADR 0019 §2.8); added by T203 |
| – | Show in Folders | the catalog image's right-click command, with no key, switching to Folders and opening the image's folder with the image current (ADR 0030 K-Q132, T611) |
| – | Show in Catalog | the folder image's right-click command, with no key, switching to Catalog and opening the image's catalog folder with the image current when listed (ADR 0030 K-Q132, T611) |
| – | Show Folder in Catalog | the catalog image's right-click command, with no key, opening its own folder in Catalog with the image current and revealing the folder in the library (ADR 0030 K-Q176, T626) |
| – | renamed or moved; link (a junction or symbolic link); memory card; write-protected | the folder change's texts (ADR 0035 §2.2, §2.5, §2.8, T636), each naming the folder by its path: "{folder} could not be renamed or moved: {reason}" for a refusal by Windows (among them "a file in it is open in another program, or you do not have permission to change it."), the refusals before it ("{folder} is a link (a junction or symbolic link) and cannot be renamed or moved in RawStride; use File Explorer.", "{folder} is on a memory card …", "{folder} cannot be moved to another drive yet; …"), the name check ("The new name for {folder} cannot end with a space."), "{folder} was renamed or moved, but the catalog did not follow it; the catalog's check will find its images.", the refusal while an import runs (its destination or backup) and the wait for the catalog's checking and reading on the folder's disk; added by T636 |

## 4. Viewer and zoom

| Swedish | English |
|---|---|
| Anpassa / Anpassad | Fit / Fit (as an adjective: "Zoom: Fit") |
| Anpassa ↔ 100 % | Fit ↔ 100% |
| Zooma in / Zooma ut | Zoom In / Zoom Out |
| Zooma vid pekaren / zoom mot pekaren / zoom mot mitten | Zoom at Pointer / zoom to pointer / zoom to centre (G5) |
| Förbereder RAW … | Preparing RAW … |
| RAW-rendering, Inbäddad JPEG (kamerans rendering) | RAW rendering, Embedded JPEG (camera rendering) |
| förhandsbild / förhandsvisning | preview |
| miniatyr | thumbnail |
| färgprofil, skärmprofil | colour profile, display profile (G5) |
| minnesbudget | memory budget ("the TIFF file is too large for the memory budget"; added by T118) |
| kamerainformation | camera information |
| Kamera, Objektiv, Brännvidd, Bländare, Exponeringstid, ISO, Tagen | Camera, Lens, Focal Length, Aperture, Exposure Time, ISO, Taken |
| Exponeringskompensation, Bildstorlek | Exposure Compensation, Image Size (added by T372) |
| Serienummer | Serial Number (Info, ADR 0020 C1, added by T374). The filter's Camera value shows the serial number in parentheses after the camera name when available. |
| – | corrected ("2026-10-30 15:03:12 (corrected)": Info's Taken shows a capture time, read from XMP, that differs from the camera's own; ADR 0020 C2, added by T377); Camera time (the tooltip of a corrected Taken: "Camera time: …") |
| EV | EV (exposure value, the unit of Exposure Compensation, added by T372) |
| – | Rotate Left / Rotate Right (turn the image 90° anticlockwise / clockwise; for a RAW the turn is written to its sidecar, for a JPEG, TIFF or DNG to the file's Exif orientation; the pixels are never changed; ADR 0024; added by T236) |
| – | rotation (the turn RawStride shows and writes: "Could not save the rotation for {name}: {error}", "Rotations cannot be saved for this file type."; ADR 0024; added by T236) |

## 5. Import

| Swedish | English | Note |
|---|---|---|
| Importera, Starta import, Ny import | Import, Start Import, New Import | |
| Källa, Mål, Backup | Source, Destination, Backup | |
| Välj…, Välj källa / mål / backupmål | Choose…, Choose Source / Destination / Backup Destination | |
| Mappmall, Filnamnsmall | Folder Template, File Name Template | |
| Jobb, Första nr | Job, First Number | |
| Förhandsvisning, Förhandsvisar …, Sök igen | Preview, Previewing …, Search Again | |
| Kopierar och verifierar | Copying and verifying | |
| namnkrock, finns redan, bara backup | name conflict, already exists, backup only | |
| Mata ut kortet … (inget raderas från kortet) | Eject the card … (nothing is deleted from the card) | |
| Klar / Avbruten / Misslyckades | Done / Cancelled / Failed | |
| Dölj, Stäng | Hide, Close | |
| IPTC-mall, Mallen, Variabler | IPTC Template, the template, Variables | added by T117 |
| – | Metadata Template | the template window's title ("Metadata Template – {file}" once a file is loaded or saved) and the Save and Load dialogs' file type (ADR 0017 U13c); added by T291 |
| – | Clear Form, Load…, Save…, Close | the template window's buttons (ADR 0017 U13c); added by T291 |
| – | the + box ("+") | the box beside a checked list of plain text values in the template window: "Add the template's entries after the image's own instead of replacing the list." (U13-Q12); the check box of each field: "Use this field in the template."; added by T291 |
| – | Discard the changes to the template?, Discard, Cancel; {file} already exists. Replace it?, Replace | the template window's questions before a Load or Close loses changes (U13-Q15) and before a save over a file whose name got `.xmp` added; added by T291 |
| – | Metadata Template:, Choose…, Edit…, None; Choose Metadata Template; Reading the metadata template…; the template reader | the import dialog's template row and its buttons (`None` also the row's text without a template), the open dialog's title, the line shown while the file is read at Start, and the thread that reads it ("The metadata template {file} could not be read: the template reader has stopped."; ADR 0017 U13c, U13-Q6, U13-Q17); added by T295 |
| – | Use for This Import; {file} (changed for this import); Not saved (this import only) | the template window's button, shown when it was opened from the import dialog, that hands the form to that import without saving a file, and the import dialog's template row while such a change applies, with the chosen file's name or without a file (ADR 0017 U13-Q21); added by T298 |
| – | Apply Template; Choose File…; Apply the template {name} to {n} images?; Apply | the right-click menu's submenu after Metadata…, listing the templates folder's files by name without `.xmp`, then Choose File…, which opens the open dialog; the question asked before the chosen template is written to the target images (`{name}` the file name without `.xmp`, "1 image" in the singular), with "{m} images without metadata support are left out." when some were, and its button that writes, beside Cancel (ADR 0017 U13-Q8, U13-Q26, U13-Q27); added by T303 |
| enhet | drive | "The source is not a drive"; added by T118 |
| mata ut, utmatat | eject, ejected | "E: has been ejected and can be removed."; added by T118 |
| Säker borttagning av maskinvara | Safely Remove Hardware | Windows' own name; "Use Safely Remove Hardware in the taskbar."; added by T156 |
| Utforskaren | File Explorer | Windows' own name; added by T118 |
| fullständig sökväg | full path | "The source must be a full path: …"; added by T118 |
| Kopiera bara nya bilder / importerade tidigare | Copy new images only / imported earlier | the import dialog's check box and the files the card's ingest register leaves out ("3 files imported earlier were left out."); added by T158 |
| Markera kortet som importerat | Mark Card as Imported | the start button when nothing is copied (T166) |

## 6. Metadata window, info and settings

| Swedish | English | Note |
|---|---|---|
| Metadata – {fil} | Metadata – {file} | |
| Olösta konflikter / Konflikter / olöst | Unresolved Conflicts / Conflicts / unresolved | |
| Varningar, Meddelanden | Warnings, Notices | |
| Övrig metadata | Other Metadata | |
| – | Content, Creator and Rights, Time and Place, Assignment | the metadata window's sections (ADR 0017 U10-Q1); added by T123. Each section has a band with "+" / "−" and no "…" menu (U17-Q10, T364) |
| – | Rating and Label | the sixth section of the metadata window (ADR 0017 U10-Q1, U10c); added by T124. Its band has "+" / "−" and no "…" menu (U17-Q10, T364). Its buttons use the terms of §2 (No stars, 1 star / {n} stars, Reject, the label names, No label) |
| – | Licence (PLUS) | the section of the PLUS release fields, Data Mining and Digital Source Type, between Assignment and Rating and Label (ADR 0017 U10-Q1, U10d-Q6); added by T128. Its band has "+" / "−" and no "…" menu (U17-Q10, T364). Its field names are IPTC's (§1, `property_label`) |
| – | Unknown value: {value} | the extra entry of a choice list for a value of the file outside its vocabulary (U10d-Q4); added by T128 |
| – | {field} {value} is not in the PLUS list | the warning of a PLUS choice-list value outside its vocabulary (ADR 0007 §11); added by T128 |
| – | None, Not Applicable, Unlimited Model Releases, Limited or Incomplete Model Releases | the choices of Model Release Status (`MR-NON`, `MR-NAP`, `MR-UMR`, `MR-LMR`), the PLUS vocabulary's own labels (U10d-Q3); added by T128 |
| – | None, Not Applicable, Unlimited Property Releases, Limited or Incomplete Property Releases | the choices of Property Release Status (`PR-NON`, `PR-NAP`, `PR-UPR`, `PR-LPR`); added by T128 |
| – | Age Unknown, Age 25 or Over, Age 24 … Age 15, Age 14 or Under | the choices of Minor Model Age Disclosure (`AG-UNK`, `AG-A25`, `AG-A24` … `AG-A15`, `AG-U14`); added by T128 |
| – | Unspecified - no prohibition defined, Allowed, Prohibited for AI/ML training, Prohibited for Generative AI/ML training, Prohibited except for search engine indexing, Prohibited, Prohibited, see Other Constraints property, Prohibited, see Embedded Encoded Rights Expression property, Prohibited, see Linked Encoded Rights Expression property | the choices of Data Mining (the nine `DMI-` codes, in this order); added by T128 |
| – | Digital capture sampled from real life, Multi-frame computational capture sampled from real life, Digitised from a transparent negative, Digitised from a transparent positive, Digitised from a non-transparent medium, Human-edited media, Edited using Generative AI, Algorithmically-altered media, Digital creation, Data-driven media, Created using Generative AI, Pure algorithmic media, Screen capture, Virtual event recording, Composite of elements, Composite of captured elements, Composite including generative AI elements | the choices of Digital Source Type (the 17 current IPTC NewsCodes, in the vocabulary's order), IPTC's own English labels; added by T128 |
| – | Original media with minor human edits, Created by software, Digital art | the retired Digital Source Types (`minorHumanEdits`, `softwareImage`, `digitalArt`), shown only when a file has one; added by T128 |
| OK, Avbryt, Spara, Släng | OK, Cancel, Save, Discard | |
| Föregående, Nästa, Spara och nästa | Previous, Next, Save and Next | |
| Kopiera alla fält, Klistra in alla fält | Copy All Fields, Paste All Fields | the metadata window's buttons (ADR 0017 §2.3.1, U12b-Q5); added by T125. The Paste tooltip: "1 field from {file}" / "{n} fields from {file}" |
| – | Load Template…, Save as Template… | the metadata window's buttons after Paste All Fields (ADR 0017 U13-Q22); added by T301. A refused save: "No field shown has a value to save as a template." / "Not saved as a template: {reason}" |
| Använd på alla markerade | Apply to {n} Marked; Apply to All Marked | the metadata window's button with two or more images marked, and the title of its confirmation (ADR 0017 §2.3.1, U12c); added by T126. Under the window's title: "1 image marked" / "{n} images marked" |
| – | Write, Writing {i} of {n} … | the confirmation's button and the progress of "Apply to All Marked"; added by T126. The question: "Write {k} changed fields to {n} images?" (singular "1 changed field", "1 image") |
| – | Changed: …, Emptied: …, Emptied only on this image: …, Skipped: {m} files | the confirmation's lines (U12c-Q4); added by T126. "Skipped: 1 file" in singular |
| – | Written to {w} of {n} images.; Unresolved conflict kept: {file} ({property}) | the summary of "Apply to All Marked" (U12c-Q6); added by T126. "Written to {w} of 1 image." in singular |
| – | Reading positions: {i} of {n} images; {k} of the {n} other images already have another position.; The position is removed from {k} of the {n} other images.; Leave their positions as they are | "Apply to All Marked" with a changed position (ADR 0028 L1-Q5, L1-Q9): the progress of the read of the other images' positions before the confirmation, the confirmation's line for a set or an emptied position (left out when no image counts), and its check box, ticked when it opens; added by T552. In singular "Reading positions: {i} of 1 image", "1 of the {n} other images already has another position." and "… of the 1 other image" |
| – | Add Location, Remove, Copy from Location Created | the buttons of the location lists in Time and Place: under each list, on each entry, and under Location Shown (ADR 0017 U11a-Q2, U11a-Q4, U11a-Q6); added by T136. "Copy from {list}" takes the list's name from `property_label` |
| – | Position, Altitude | the two lines under Location Created in the metadata window (ADR 0028 L1-Q1, L1-Q12, T550). Position is latitude and longitude together. Its hover text is "Enter latitude and longitude in decimal degrees or degrees, minutes and seconds." Altitude is in metres. Its hover text is "Enter altitude in metres. Use a negative value below sea level." |
| – | Use a decimal point instead of a comma in numbers.<br>Enter both latitude and longitude.<br>Enter coordinates in decimal degrees or degrees, minutes and seconds.<br>Latitude must be between −90° and 90°.<br>Longitude must be between −180° and 180°. | the Position line's errors (T550). The decimal-point error also applies to Altitude. |
| – | Enter altitude as a number in metres.<br>Altitude must be between −100,000 and 100,000 metres.<br>Enter a position before entering an altitude. | the Altitude line's errors (T550). |
| – | Add {list}, At most {n} entries, Copy from Creator, Address | the structure lists of T139 (ADR 0017 U11b-Q6): "Add Genre", "Add Image Creator", … under each list (the locations keep "Add Location"; "Remove" on each entry as there); the tooltip of a disabled Add at the list's limit ("At most 1 entry" in singular); the button under Image Creator (U11b-Q4; "Creator" from `property_label`); the collapsed line over a Licensor entry's address (U11b-Q3); added by T139 |
| – | Work, Cell, Fax, Home, Pager | the telephone types of a Licensor entry (PLUS `work`, `cell`, `fax`, `home`, `pager`), the LDF file's labels with a capital letter; an unknown value is "Unknown value: {uri}"; added by T139 |
| – | Add {list}, More, Copy from Person Shown | the structure lists of T143 (ADR 0017 U11c-Q8): "Add Person Shown in the Image with Details", "Add Product Shown in the Image", "Add Artwork or Object in the Image", "Add Contributor", "Add CV-Term About Image", "Add Image Registry Entry" under each list; the collapsed line over an Artwork or Object entry's eleven further sub-fields (U11c-Q3); the button under Person Shown with Details (U11c-Q6), shown as "Copy from Person Shown in the Image" because the name comes from `property_label`, as "Copy from Creator"; added by T143 |
| Spara ändringarna? / Ändringar som inte sparades | Save changes? / Unsaved changes | |
| Sparar … / Sparat. | Saving … / Saved. | |
| Ändrad | Changed | |
| kontrollsumma | checksum | IIM digest (ADR 0007 §5.1) |
| teckenkodning | character encoding | |
| avkortat / kortades | truncated | |
| säkerhetskopia | backup | the `.pwbak` file (ADR 0007 §9.4) |
| skrivskyddad | read-only | |
| Inställningar | Settings | |
| Skapa IPTC-IIM för kompatibilitet med äldre system | Create IPTC-IIM for compatibility with older systems | ADR 0007 §5.2 quotes the Swedish text; it changes with the translation |
| Teckenkodning för äldre IPTC- och Exif-text | Character encoding for older IPTC and Exif text | |
| västeuropeisk | Western European | |
| sidofil, XMP-sidofil | sidecar, XMP sidecar | the `.xmp` file next to a RAW file; added by T117 |
| skrivlogg | write log | the write journal (T91); added by T117 |
| slutkontroll | final check | the check after a safe write (ADR 0007 §9.5); added by T117 |
| Registerpost, post-id, organisation | Registry entry, item ID, organization ID | the IPTC Registry Entry; added by T117 |
| Förslag till … | Suggested … | "Suggested Date Created from the camera"; added by T117 |
| Metadatafel | Metadata error | added by T117 |
| – | Recent, My Values, Add to My Values, No values yet, ▼, × | the list of recent and saved values beside a one-line field of the metadata window (ADR 0017 U12a-Q5, U12a-Q7): its two headings, its last entry and its line with no values; the button "▼" (tooltip "Recent and saved values", also opened with Alt+↓) and "×" beside an own value, which removes it; added by T141 |
| – | Histogram, RAW data, Embedded JPEG, TIFF, Clipped: R {r} %  G {g} %  B {b} %, Clipped at {percent} %: R {r} %  G {g} %  B {b} %, Deep shadows: {s} %, Deep shadows ({ev} EV): {s} %, No histogram for this file | the Histogram section of the preview's right column and of the inspector (ADR 0017 §2.6, U7-Q7, U7-Q8): its heading; under the histogram where the numbers come from (the unpacked RAW data, the embedded JPEG or a JPEG file, the TIFF file's image), the share of each channel's pixels at the clipping level and the share of the pixels in the deepest shadows, in percent with two decimals; the line for a file with no statistics. While the statistics are first read the section shows "Reading …" (§7); added by T142. Each line for RAW data names its level when it differs from the default (ADR 0027 W7-Q9, T357) |
| – | Clipping, Clipped highlights (J), Deep shadows (Shift+J), No clipping map for this file; Show Clipped Highlights, Show Deep Shadows | the clipping overlays of the preview (ADR 0017 §2.6, U7b-Q5, U7b-Q9, U7b-Q10): the Clipping section of the preview's right column (its heading, the check boxes of the two overlays with their keys, and the line for a file with no clipping map; while the map is made the section shows "Reading …"), and the two items in the preview's right-click menu ▸ View (J and Shift+J). "Clipped highlights" are the pixels at the clipping level and "Deep shadows" the deepest shadows, as in the Histogram section (T142's row above); the "clipping map" is the map of both that the marks on the image are drawn from; added by T148. Choose the colours in Settings ▸ Marks and Histogram ▸ Marks. Clipped highlights default to red and deep shadows to blue (T358). |
| – | Focus marking, Show Focus Marking | edges of high local contrast marked on the image in the preview (ADR 0017 §2.6, U9-Q1–U9-Q4); "Show Focus Marking" (E) in the preview's right-click menu ▸ View, ticked when on; added by T168. Choose the colour in Settings ▸ Marks and Histogram ▸ Marks. Focus marking defaults to green (T358). |
| – | All Camera Data, Reading camera data …, The camera data could not be read: {reason}, No tags match the search., Copy | the section of the inspector and the preview with every tag ExifTool reads in the image file (ADR 0023). Search covers tag names and values. Added by T370. |
| – | Location; {latitude}, {longitude} · {altitude} m; Source: Camera; Source: Added; Position could not be read; Show on Map; Copy; Show the image on the map; Copy the position; Set on Map…; Click on the map to set the position | the Location section in the inspector and the preview (ADR 0028 L4): a small map with a pin, the position's coordinates with five decimals and, when the image holds one, its altitude in whole metres (negative below sea level), and whether the position is the camera's (Camera: from the camera, or the same as the camera's) or was added in RawStride or another program (Added). An image on a disk not connected shows the catalog's coordinates without the altitude or the source. "Position could not be read" when the read failed or the position is not a number. Without a position the section shows "No position" (the Map view's row above). While it reads, the section shows "Reading metadata …". Show on Map and a click on the small map open the Map view with the current image's pin in view. Copy puts the coordinates on the clipboard. The buttons' hover texts are "Show the image on the map" and "Copy the position". Added by T583 and T584. Remove Position follows Copy while a position is shown: greyed for a camera position, with the hover text "The camera's position is never changed." (ADR 0028 L5-Q6; the map strip's row above; T594). Set on Map… comes first while the section shows No position for a file type with metadata support, with the hover text "Click on the map to set the position"; greyed for an image on a disk not connected (hover "Volume not connected.") and while metadata is written. It opens the Map view, where a click sets the image's position (the Map view's row above; ADR 0028 L5-Q5; T595). |
| – | Focus point, Show Focus Point | The camera's focus point or points from the file's maker note, drawn on the image in the preview and on both sides of the compare for Sony ARW and JPEG files in this version (ADR 0027 §3.9). The frame uses the camera's own size. A small square of a fixed size on the screen shows a point without a size. The image area displays "No focus point in this file" when no point can be drawn or "The focus point could not be read" when the read fails. "Show Focus Point" (Shift+E) in the preview's right-click menu ▸ View is ticked when on. The setting persists between sessions and can be on together with the focus marking. Choose the colour in Settings ▸ Marks and Histogram ▸ Marks. |
| – | Editor crop, Show Crop | The crop saved by an image editor in the adjacent `.dop` file (ADR 0027 §3.10). The preview and each side of the compare draw it as a white frame with the area outside dimmed. A straightened crop can have an angled frame clipped to the image. The image area displays "No crop saved for this image" when there is no crop, or "The crop could not be read" when reading or placing it fails. In the preview and the compare, choose the image's right-click menu ▸ View ▸ Show Crop or press Shift+C. The menu item is ticked when on. The setting persists between sessions and can be on together with the other marks. Reload or leave and return to read an edited crop again. |
| – | Marks, Clipping level, Deep shadows, Focus threshold, Clipped highlights colour, Deep shadows colour, Focus marking colour, Focus point colour, Red, Orange, Yellow, Green, Cyan, Blue, Magenta, White | Settings ▸ Marks and Histogram ▸ Marks (ADR 0027 W7-Q1–W7-Q5, W7-Q10). Clipping level is a percentage of the span from black to white in RAW data. Deep shadows is measured in EV below the white level in RAW data. Lower Focus threshold values mark more edges (T357). All four colour settings offer the same eight named colours (T358, T367). Focus point colour defaults to red (ADR 0027 W9-Q9). |
| – | Fine details, Show Fine Details, Fine | the full-resolution RAW rendering reduced for views below 50 % (ADR 0027 §3.1, W2); "Show Fine Details" (D) in the preview's right-click menu ▸ View, ticked when on; "Fine" is its mark in the preview's row of adjustment marks, dimmed while paused; added by T314 |
| – | Compare, Held image | comparing two images in the preview (ADR 0017 §2.2, U6; U6-Q4–U6-Q6, U6-Q12): "Compare" is the mode that shows two images side by side or above and below, and its item in the preview's right-click menu ▸ View (C); the "held image" is the one that stays in place (left or on top) while the current image (right or below) is stepped, rated and labelled as in the preview. Each side has a line "{file} · {source} · {zoom}%" at its top, with the source named as in the status line (RAW rendering, Embedded JPEG, JPEG file, TIFF file) and "(Fit)" after the percent at fit; added by T151 |
| – | Hold Current Image, Swap Images, Above and Below | the compare's other items in the preview's right-click menu ▸ View (ADR 0017 §2.2, U6-Q6, U6-Q7, U6-Q12), after "Compare" (C): "Hold Current Image" (K) makes the current image the held image; "Swap Images" (Shift+K) lets the held and the current image change places; "Above and Below" (V) shows the two images above and below each other instead of side by side, ticked when on. The three are greyed outside the compare; added by T153 |
| – | Lock Zoom and Position | the compare's lock, an item in the preview's right-click menu ▸ View (ADR 0017 §2.2, U6-Q8, U6-Q12) after "Above and Below" (L): when on, the held image shows the same zoom level and the same point of the image as the current image, and the mouse on either side moves both; ticked when on, remembered, greyed outside the compare; added by T154 |
| – | `_rejected`, `_picked` | the subfolders, in the image's own folder, that rejected (X) and picked (P) images are moved to with their companion files when "Move Rejected and Picked Images to Subfolders" is on (ADR 0017 §2.6, U9-Q5–U9-Q9); folder names, not translated; in a folder of either name nothing is moved (U9-Q9); added by T172 |
| – | move back | what an undo does to the files of a move (ADR 0017 U9-Q5–U9-Q9; the undo is U9-Q8): "1 image moved back.", "{count} images moved back.", "{file} could not be moved back: {reason}", "There is no move to undo."; a failed move is "{file} could not be moved: {reason}"; added by T172 |
| – | Move Rejected and Picked Images to Subfolders, Move to Picked, Undo Move | the moves' menu items (ADR 0017 U9-Q5–U9-Q9): in the Image menu, the check box "Move Rejected and Picked Images to Subfolders" (off by default, remembered); "Move to Picked" (P), greyed while the check box is off; "Undo Move" (Ctrl+Z), the first item of the Edit menu, which undoes moves only. Named by T172, the items come with T174 |
| – | qualifier | an XMP qualifier on a value, for example on one keyword of Keywords (not the language `xml:lang` of a Lang Alt entry); a list whose items have qualifiers is shown but never written (ADR 0007 §8): "{field} has qualifiers RawStride cannot keep, so it is shown but never changed" in the info panel, "{field} was not written: it has qualifiers RawStride cannot keep" after a write; added by T193 |
| – | External Programs | the heading of the Settings window's section with the list of programs the chosen images can be opened in, at most five, the first the default program (ADR 0019 §2.1, E-Q1, E-Q2); added by T200. Also the name of the Settings window's page with that list, which Ctrl+E opens while the list is empty (ADR 0017 U10b-Q6); added by T278 |
| – | Add… | the button under the list of external programs in the Settings window, which opens the file dialog "Choose a Program" (ADR 0019 E-Q2); added by T200 |
| – | Move Up | the button on each row of the list of external programs in the Settings window, which moves the program one place up (greyed on the first row; ADR 0019 E-Q2); added by T200. Also the button before each section and each item on the Settings window's page Metadata Window, which moves it one place up (an item inside its section; greyed on the first; ADR 0017 U10b-Q6); added by T278 |
| – | No programs added. | the line in the Settings window's section External Programs while the list is empty (ADR 0019 E-Q2); added by T200 |
| – | Choose a Program | the title of the file dialog opened by "Add…" in the section External Programs (ADR 0019 E-Q2); added by T200 |
| – | Programs | the name of the `.exe` filter of the file dialog "Choose a Program" (ADR 0019 E-Q2); added by T200 |
| – | At most {n} programs | the tooltip of the disabled "Add…" when the list of external programs is full ("At most 1 program" in singular; ADR 0019 E-Q1); added by T200 |
| – | Edit File | the field for the edit file pattern in a program row on the External Programs page (ADR 0029 §2.1.2); added by T411 |
| – | Export | the field for the export pattern in a program row on the External Programs page (ADR 0029 §2.1.2); added by T411 |
| – | Use DxO PhotoLab Profile | the button that fills in both patterns for DxO PhotoLab (ADR 0029 P-Q17); added by T411 |
| – | pattern errors | shown under an invalid field: "The pattern is empty.", "A folder or file name in the pattern is empty.", "A name in the pattern holds a character not allowed in file names, or starts or ends with a space, or ends with a dot.", "A subfolder cannot be . or .. or hold braces.", "The pattern names the image itself.", "Only {file}, {base} and {ext} can stand in braces.", "The file name needs {file} or {base}." Notes: "DxO PhotoLab's setting "Synchronize metadata with XMP sidecar files" must be on, or it can write its own values over RawStride's." and "Edit File and Export name the files a program leaves beside an image: {file} is the image's file name, {base} the name without its extension, {ext} the extension, and a subfolder may come first, as in `Exports\{base}.jpg`. An edit file's suffix is added to Companion File Suffixes on Save." Save tooltip: "A pattern on the page External Programs is not valid."; added by T411 |
| – | General | the Settings window's first page, with the IIM check box, the encoding and the theme; the window opens on it from Settings… (ADR 0017 U10b-Q6); added by T278. The field Companion File Suffixes added by T281 |
| – | Metadata Window | the Settings window's page where the user chooses which sections and items of the metadata window are shown, and in which order; what is hidden is shown read-only under Other Metadata (ADR 0017 §2.3.1, U10b-Q2–U10b-Q6); added by T278 |
| – | Restore Defaults | the button under the Settings window's page Metadata Window that sets every section and item back to shown in the default order (not the sections' open or collapsed state); applied by Save (ADR 0017 U10b-Q6); added by T278. Also the button under the page Keyboard Shortcuts that gives every action its default keys back (the whole map), applied by Save (ADR 0017 U8-Q7); added by T281. On Preview and Marks and Histogram, it resets the settings on that page. Save applies the changes (ADR 0017 U16-Q4, T360). |
| – | Keyboard Shortcuts | the Settings window's fourth page, where each changeable action's two keys are changed or cleared, the actions under the names of their menus (File, Edit, Image, View); its names are the menu texts, "Open in First Program" for the first external program's key and "Marked only" (ADR 0017 §2.4, U8-Q7); added by T281 |
| – | Action, First Key, Second Key | the headings of the page Keyboard Shortcuts' three columns: the action's name, then each of its two key slots with Change and Clear. The first key is the one the menus show (U8-Q2); the Action column's width is changed by dragging the line between Action and First Key and kept between sessions (ADR 0017 U8-Q15); added by T286 |
| – | Change, Press a key… | the button of a key slot on the page Keyboard Shortcuts, which waits for the next key press; while it waits the slot shows "Press a key…". Escape, a click elsewhere, another page, Save and Cancel end the wait. A refused key is named under the row: "Ctrl+Alt is not allowed", "Shift, Ctrl or Alt alone is not allowed", "This key cannot be changed", "Used by {action}" (U8-Q4, U8-Q5, U8-Q7); added by T281 |
| – | Clear (a key) | the button of a key slot on the page Keyboard Shortcuts, which takes the slot's key away; an empty slot shows "–" (U8-Q7). Not the clearing of a field, a filter or a marking; added by T281 |
| – | The keyboard shortcuts could not be saved: {error} | the warning when `keys.txt` cannot be written; the keys still apply until RawStride closes (U8-Q6); added by T281 |
| – | Companion File Suffixes | the field on the Settings window's page General with the suffixes, separated by commas, of the companion files that move with an image; the note under it: "Files with these suffixes move with an image; empty means the default" (`dop, pp3, on1`; ADR 0017 U8-Q10, U9-Q10); added by T281 |
| – | Preview (Settings page) | the Settings page for the preview's display settings, with the sections Sharpening, Shadows and Exposure. Restore Defaults resets all three sections, and Save applies the changes (ADR 0027 W3, W5-Q6, §4.4). For the image preview, see "preview" in §4. For the import's "Preview", see §5. Added by T317, updated by T334, T340 and T360 |
| – | Marks and Histogram (Settings page) | the Settings page with the sections Marks and Histogram. Restore Defaults resets both sections and Save applies the changes (ADR 0017 U16-Q4, T360). |
| – | Catalog (Settings page) | the Settings page where the catalog is turned on or off and its folders are chosen. Save applies the changes (ADR 0030 §5.2, T458). |
| – | Map (Settings page); Built-in map; Street map from the internet (OpenStreetMap); Disk space for map tiles; MB; Empty; The kept map tiles were removed.; The map tiles could not be removed: {error} | the last Settings page, where the maps' background is chosen and the disk space of the kept map tiles is set (ADR 0028 L9, L9-Q3, L9-Q7, T589). Built-in map is the map drawn without network (the default); Street map fetches map tiles from OpenStreetMap, and the note under the choice says what its servers see. Map tiles are the square street map images fetched from the provider and kept on this PC up to the disk space (50–20,000 MB, default 500). The choice and the space apply at Save; Empty removes the kept map tiles at once and shows its result until the window closes. Restore Defaults sets the page back. For the Map view, see "Contact Sheet; Map" in §3. |
| – | Folders \| Catalog | the switch at the top of the Library when the catalog is on. Folders mode shows Folders, Favorites and Recent with its own tabs. Catalog mode shows the Catalog and Collections sections with its own catalog tabs (ADR 0030 K-Q124–K-Q125, T619). View ▸ Folders and View ▸ Catalog choose the same, also with the library column hidden (ADR 0030 K-Q157, T620). |
| – | Catalog (Library section) | the section in Catalog mode, with All Photos and its dates, Last Import, Missing, Could Not Be Read and the catalog folders grouped by disk (ADR 0030 K-Q78, T500). |
| – | Collections (Library section) | the section below Catalog in Catalog mode, with the smart collections in alphabetical order; a click on one opens its tab. Shown only while the catalog is open in this window (ADR 0030 K-Q179, T672). |
| – | smart collection | a name and rules kept by RawStride in a file beside its settings; it holds the catalog's images that match all, any or none of the rules, and no list of images (ADR 0030 §5.10, T671 and T672). In the user's texts it is a collection. |
| – | {name} ({count}) | the row of a collection in the Collections section with its number of images, as "Best (1,234)": those that its tab shows when it is opened. The row has only the name until the number has been counted. The numbers are counted again after the catalog has changed, only while the section's rows are shown (ADR 0030 K-Q186, K-Q216, T673). |
| – | There are no collections yet. | the text of the Collections section when there are none (T672). |
| – | {name} (cannot be opened); This collection cannot be opened. A newer version of RawStride may have made it. | the weak row of a collection whose rules this version does not know, and its hover text; a click opens nothing (T672). |
| – | The collections could not be read from {path}: {reason}. Mend the file or move it away, then start RawStride again. | the text of the Collections section when the file of collections cannot be read; the file is left as it is (ADR 0030 K-Q208, T672). |
| – | New Smart Collection or Group; New Smart Collection…; New Group… | the hover text of the plus sign on the heading of the Collections section, and the items of the menu it opens. The sign is absent while the file of collections cannot be read (ADR 0030 K-Q180, K-Q190, K-Q208, T674 and T722). |
| – | New Collection | the title of the window that New Smart Collection… opens. Save makes the smart collection and opens its tab (ADR 0030 K-Q180, K-Q209, T674). |
| – | group (of collections) | a name under which smart collections and other groups lie, kept in the file of collections. A group and a collection beside each other may have the same name, two groups may not (ADR 0030 K-Q190, K-Q229, T722). |
| – | New Group; Rename…; Rename Group | the title of the window that New Group… opens, with a name and a group; the item in a group's right-click menu; and the title of the window that it opens, with the name alone. No tab is opened for a new group (ADR 0030 K-Q190, K-Q223, T722). |
| – | Group; Top Level; {group} › {group} | the field in the window of a collection and of a new group that shows the group it is saved in, after those above it; of more than six, those in the middle are left out ("…"). Top Level stands for no group. Something new starts in the group whose tab is shown, and Save as Smart Collection… at Top Level. Another group in Edit moves the collection (ADR 0030 K-Q184, K-Q228, T722). |
| – | Choose Group…; Choose Group | the button beside the field Group, and the title of the folding list of the groups that it opens (ADR 0030 K-Q228, T722). |
| – | {name} (in {group}); {name} (at Top Level) | a collection in the question of Remove… and in the texts on folders whose new place could not be saved, when another collection has the same name (ADR 0030 K-Q191, T722). |
| – | Another group in the same place already has this name.; This group is no longer in the file of collections, so its name cannot be saved. Close this window.; This group has been changed in the file of collections since this window was opened, so nothing can be saved here. Close this window and choose Rename… again.; The chosen group is no longer in the file of collections. Choose the group again.; The chosen group, or one above it, has been changed in the file of collections since it was chosen. Choose the group again.; The group cannot be saved while the catalog is not open here. … | why Save is greyed in the window of a group, and for the chosen group also in that of a collection (ADR 0030 K-Q208, K-Q217, T722). |
| – | The group could not be saved: {reason}. | in the window of a group when Save has failed. When another program has changed the file, it says to have the file read again (ADR 0030 K-Q208, T722). |
| – | Edit…; Edit Collection | the item in a collection's right-click menu, and the title of the window it opens, filled in with the collection's name and rules. A rule that is not touched is saved exactly as it was. Greyed for a collection that cannot be opened (ADR 0030 K-Q181, T674). |
| – | Name; Match; All of the rules; Any of the rules; None of the rules | in the window of a collection: its name, and how many of its rules an image must match (ADR 0030 K-Q180, T674). |
| – | Save as Smart Collection… | the command in the Catalog menu and in View ▸ Filter that opens the window New Collection filled in from the tab: its search as an Any Text rule, its stars, its labels and its filter rows, and for the tab of a collection that matches all of its rules those rules first. The folder of a folder's tab is not filled in. Nothing is saved before Save, and the tab stays as it is. It has no key (ADR 0030 K-Q183 and K-Q212, T705). |
| – | This folder is not in the catalog, so its images will not be found. | the line in the window that Save as Smart Collection… opens from a folder's tab in Folders, when the folder lies under none of the catalog's folders. Save is not greyed by it (ADR 0030 K-Q221, T705). |
| – | A collection needs the catalog, which is not open here. See Catalog in Settings.; This tab shows no folder and nothing from the catalog.; Last Import, Missing, Could Not Be Read and No Capture Date cannot be saved as a collection, since no rule describes them.; This tab's collection matches any or none of its rules, so the tab's own search and filter cannot be added to it. Choose Show All to save the collection's rules alone.; This tab's collection has been removed.; The rules of this tab's collection cannot be read. A newer version of RawStride may have changed them. | the hover text of Save as Smart Collection… while it is greyed. When the file of collections cannot be read, the hover text is that of the Collections section (ADR 0030 K-Q183 and K-Q208, T705). |
| – | Add Rule | the button that adds an empty rule in the window of a collection (T674). |
| – | rule | one condition of a smart collection: a field, a condition and a value. The fields are those of the Filter window and also Any Text, Rating, Label and Folder (ADR 0030 K-Q180, T674). |
| – | Any Text | the field of a rule that looks for a text in the same fields as the search box (ADR 0030 K-Q180, T674). |
| – | Folder (field of a rule); {folder} on {disk} | the field of a rule that asks for a folder, and its folder while the disk is not connected. The folder covers its subfolders, and a disk everything on it. The rule follows when RawStride renames or moves the folder, or it is located in the catalog (ADR 0030 K-Q207, T674 and T704). |
| – | Choose Folder…; Choose Folder; Choose; Choose a folder | the button of a Folder rule, the title of the list of the catalog's disks and folders that it opens, the button that takes the selected one, and what an unfinished Folder rule says (ADR 0030 K-Q180, T704). |
| – | The rule finds the images in the folder and its subfolders. A disk stands for everything on it.; The catalog has no folders yet.; The catalog's folders have not been read yet. | above the folders in that list; in the list of a catalog without folders; and the hover text of Choose Folder… while it is greyed (T704). |
| – | Folder not found (in a rule) | beside the path of a Folder rule whose folder the catalog no longer has or shows as not found. Not said of a disk that is not connected. The collection can be saved all the same (ADR 0030 K-Q207, T704). |
| – | The folder's new place could not be saved in the collection {names}: {reason}. The collection uses the new place, and RawStride tries to save it again with the next change of a collection and when it closes. | the status line and Tasks after a folder was renamed, moved or located and the file of collections could not be written; with several collections, "collections". When another program has changed the file, it instead says to have the file read again and choose the folder again (ADR 0030 K-Q207, K-Q219, T704). |
| – | Collections Not Saved; The new place of a renamed or moved folder could not be saved in the collection {names}: {reason}. When the catalog is open again, choose the folder again in the collection. | the title and text of the dialog as RawStride closes, when the last try failed too; the text alone is in the status line and Tasks when the catalog is turned off or lost (ADR 0030 K-Q218, T704). |
| – | Enter a name.; Another collection already has this name.; Add at least one rule.; A rule is not complete. | why Save is greyed in the window of a collection (ADR 0030 K-Q184, T674). |
| – | The collection cannot be saved while the catalog is not open here. Close this window and turn the catalog on in Settings, or start RawStride again. What was typed here is then lost. | why Save is greyed when the catalog has been lost while the window of a collection is open (ADR 0030 K-Q217, T674). |
| – | This collection is no longer in the file of collections, so the changes cannot be saved. Close this window.; This collection has been changed in the file of collections since this window was opened, so nothing can be saved here. Close this window and choose Edit… again. | why Save is greyed when the edited collection is gone from the file, or is another there (T674). |
| – | The collection could not be saved: {reason}.; The collection could not be saved: another program has changed the file of collections. Close this window, then turn the catalog off and on in Settings, or start RawStride again. What was typed here is then lost. | the text in the window of a collection after a failed Save; the window stays with what was typed (ADR 0030 K-Q217, T674). |
| – | Remove…; Remove the collection {name}? Only its name and rules are removed. No image is removed. This cannot be undone. | the item in a collection's right-click menu, and the question it asks. Remove takes the collection away and closes its tab (ADR 0030 K-Q185, K-Q210, T674). |
| – | The collection {name} was not removed: {reason}.; The collection {name} was not removed: another program has changed the file of collections. Turn the catalog off and on in Settings, or start RawStride again.; The collection {name} was not removed: it has been changed or removed in the file of collections. | the status line after a Remove… that failed; the collection stays (T674). |
| – | No image in the catalog matches the collection's rules. | the text of a collection's tab without images when its search box and filter are empty (T672). |
| – | Missing ({count}) | the Library row that shows the number of images marked Missing and opens the Missing tab (ADR 0030 K-Q78, T500). |
| – | Remove from Catalog… | the Catalog menu and Missing tab image menu command that asks to remove the listed target images from the catalog (ADR 0030 K-Q71 and K-Q83, T501). Also the right-click item of a folder under a catalog folder shown as not found in the Library's Catalog section: it asks to remove the folder and its subfolders from the catalog (ADR 0030 K-Q177, T663). |
| – | Remove | the button that confirms removal from the catalog, of the Missing tab's images (ADR 0030 K-Q71 and K-Q83, T501) or of a folder that is not found (ADR 0030 K-Q177, T663). Also the button that confirms the removal of a smart collection (ADR 0030 K-Q185, T674). |
| – | Could Not Be Read ({count}) | the Library row that shows the number of images the catalog could not read and opens the Could Not Be Read tab (ADR 0030 K-Q78, T500). |
| – | Use the Catalog | the check box that turns the catalog on or off at Save. Restore Defaults unticks it and keeps the folder list (T458). |
| – | Catalog Folders | the heading above the chosen folders on the page Catalog (T458). |
| – | Add Folder… | the button on the page Catalog that opens the folder dialog Add a Catalog Folder (T458). |
| – | The editor profiles have changed. Choose Update Catalog in the Catalog menu to find the edit files and exports again. | the line on the page Catalog when a connected catalog folder's links were counted with different editor profiles from the saved settings (ADR 0030 K-Q139, T565). |
| – | Start a New Catalog… | the button that offers to keep a damaged catalog under a new name and create an empty catalog immediately upon confirmation (ADR 0030 K-Q27, T458). |
| – | catalog folder | a folder the owner chose whose images the catalog keeps. Called a root in the code and in ADR 0030. |
| – | catalog tab, Catalog | a tab showing images from the catalog. Its title is Catalog, All Photos, a month and year, No Capture Date, the name of a folder, disk or collection, Last Import, Missing, or Could Not Be Read. A month's tab is named All Photos while the month's Capture Date row is absent from its applied filter. The title ends with ": {search text}" when the search box has text (ADR 0030 K-Q53, K-Q79–K-Q83, K-Q95 and K-Q123, T475, T499 and T540). |
| – | All Photos | the catalog tab for all images, subject to the catalog's hit limit and the tab's search and filters (ADR 0030 K-Q80 and K-Q94, T499). |
| – | Last Import | the catalog tab for images the catalog read from the most recent import into its folders (ADR 0030 K-Q82, T499). |
| – | Could Not Be Read | the catalog tab for images the catalog could not read (ADR 0030 K-Q83, T499). |
| – | No Capture Date | the catalog tab for readable images without a capture date (ADR 0030 K-Q95, T499). |
| – | Catalog (menu) | the menu between View and Help, with Search the Catalog, Save as Smart Collection…, Update Catalog and Read Every Image Again… (ADR 0030 §5.3, T464, §5.5, T480 and §5.10, T705). |
| – | Search the Catalog | switches to Catalog mode and focuses the search box in All Photos. The shown tab's applied search text is carried over when it is nonempty (ADR 0030 K-Q131, T620). |
| – | Reading the values…, The values could not be read: {error}, No values. | the texts of an "is one of" value list in a catalog tab's filter window while reading counts, on a read error, and when the list is empty. The list counts images in the tab's folder, month, collection or other selection, and counts the whole catalog in Catalog and All Photos. In the window of a collection it always counts the whole catalog (T674). Missing images count only in Missing and unreadable images are excluded (ADR 0030 K-Q60 and K-Q122, T478 and T540). |
| – | Narrow the list, No values match. | the hint of the box above a value list of more than 30 entries, in both kinds of tab, and the text under the picked entries when the box's text matches no other value (ADR 0030 §3.6, T478). |
| – | Update Catalog | the command that checks the catalog folders for new, changed and missing images (ADR 0030 §5.3, T464). |
| – | Locate Folder… | the command on a catalog folder shown as not found, used to say where on the same disk the folder is now. It opens the folder dialog Locate a Catalog Folder (ADR 0030 K-Q91, T532). |
| – | This Volume Moved to… | the command on a catalog disk that is not connected, used to say which connected disk has its files now. It opens the folder dialog Choose the New Disk and then asks for confirmation with the button Use This Disk (ADR 0030 K-Q92, T537). |
| – | Read Every Image Again… | the command that asks to read all images in the catalog folders again (ADR 0030 §5.3, T464). |
| – | Read Again | the button that confirms reading every image in the catalog folders again (ADR 0030 §5.3, T464). |
| – | Pause, Resume (Catalog task) | the buttons in the Tasks list that pause or resume the catalog update (ADR 0030 §5.3, T464). |
| – | Missing | a catalog image whose file was not found (ADR 0030 §5.3, T464). Shown in a catalog tab's cell and filmstrip, and in the preview (ADR 0030 K-Q76, T494). The Missing tab lists those images on connected disks (ADR 0030 K-Q83 and K-Q96, T499). |
| – | Offline | the mark on a catalog image whose disk is not connected (ADR 0030 K-Q90, T525). |
| – | Not unique | a catalog disk that several connected drives claim (ADR 0030 K-Q110). |
| – | Sharpening, Show Sharpening, USM | the unsharp mask applied to the preview at every zoom level while sharpening is turned on, never saved in the images; the section heading on the Settings page Preview (ADR 0027 §3.3, W3-Q7); "Show Sharpening" (U) in the preview's right-click menu ▸ View, ticked when on; "USM" is its mark in the preview's row of adjustment marks (W3-Q6) and the button "USM" in the preview's title line, after the RAW/JPEG control, selected while sharpening is on (W3-Q5); added by T317, the menu item and the mark by T318, the button by T323 |
| – | Exposure, Brighter, Darker, Reset Exposure | the RAW preview's temporary exposure correction (ADR 0027 §3.4, W5), in manual steps of ⅓ EV and limited to −2 to +3 EV. It is never saved. The preview's right-click menu ▸ View ▸ Exposure contains Brighter (Ctrl+↑), Darker (Ctrl+↓) and Reset Exposure (Shift+Backspace), which clears the manual steps. The "−" and "+" buttons after "USM" in the status bar step the exposure as Darker and Brighter do (ADR 0027 §4.4, W5's hand check, T339). The preview's mark shows the total, for example "+1⅓ EV". The histogram, clipping marks and focus marking use the unexposed RAW data (A-Q6). Added by T335 |
| – | Auto exposure, Auto Exposure | the correction calculated from the RAW histogram (ADR 0027 A-Q11). It is on when RawStride starts if the setting "Auto exposure at start" (Settings ▸ Preview ▸ Exposure, default on) is on (ADR 0027 §4.4, owner's decision 2026-11-26, T340). The preview's right-click menu ▸ View ▸ Exposure ▸ Auto Exposure (B) toggles it. The "A" button after "USM" in the status bar also toggles auto exposure and is selected while it is on (ADR 0027 §4.4, W5's hand check, T339). The preview's mark shows the total as "… EV auto". The histogram, clipping marks and focus marking use the unexposed RAW data (A-Q6). Added by T335, the button by T339, the setting by T340 |
| – | Camera brightness, Camera Brightness | the camera's brightness offset, worked out by comparing the green-channel medians of the RAW data and the embedded JPEG for every RAW format with an embedded JPEG at least 640 px on its long side (ADR 0027 W11, §4.10). When the JPEG gives no value, the file's own value (DNG BaselineExposure or the Fujifilm value) is used with its sign turned (ADR 0027 W5-Q5, §4.4, owner 2026-11-26; T338). The hover text names the source. The preview's right-click menu ▸ View ▸ Exposure ▸ Camera Brightness (Shift+B) toggles it. The preview's mark shows "… EV camera" or "Camera EV: none". The histogram, clipping marks and focus marking use the unexposed RAW data (A-Q6). Added by T335 |
| – | Shadows, Show Shadows | the lift of dark tones in the RAW preview (ADR 0027 §3.4, W5). The preview's right-click menu ▸ View ▸ Show Shadows (O) toggles it and the preview's mark reads "Shadows". The amount is set on the Settings page Preview. "Deep shadows" is the name of a clipping overlay. Added by T335 |
| – | Channel view, Channel, Next Channel, Previous Channel, Color, Red, Green, Blue, Luminance | the preview shows one channel or the luminance as gray in RAW and JPEG mode. The preview's right-click menu ▸ View ▸ Channel selects it, and N and Shift+N step through the choices. The selection lasts for the session. The marks are "R", "G", "B", "Lum" and "RGB". The histogram, clipping marks and focus marking do not change. A TIFF's channel is taken from the display's color space (ADR 0027 W4-Q3). Added by T347 |
| – | White balance | the preview's color balance for RAW files in RAW mode (ADR 0027 §3.5). The preview's right-click menu ▸ View ▸ White Balance lists As Shot, Auto White Balance, Daylight (LibRaw), Pick Gray and the file's presets. The histogram and overlays stay as shot. Added by T351, updated by T353 |
| – | Auto White Balance | W toggles the whole-image balance that makes the average color neutral, marked "WB auto" or "WB auto: none" if a balance could not be worked out. Added by T351 |
| – | As Shot | the camera's white balance, selected by default and marked "WB as shot" while the view is being made again after returning to it. Added by T351 |
| – | Daylight (LibRaw) | LibRaw's own daylight multipliers for every RAW file, marked "WB Daylight (LibRaw)" or "WB Daylight (LibRaw): none" if unavailable. Added by T351 |
| – | White balance preset | a balance from the file's own named presets, marked by name (for example "WB Shade" or "WB Shade: none" if the current file lacks the selected preset). Added by T351 |
| – | Pick Gray, click on gray | the preview's way to set white balance from a neutral area. Press Shift+W or choose the preview's right-click menu ▸ View ▸ White Balance ▸ Pick Gray, then click the image once. The program measures a small square of RAW data and shows the mark "WB gray". The balance applies only to this image and ends when another image is shown (ADR 0027 §3.5, W6-Q2). Added by T353 |
| – | Reset Adjustments | the item in the preview's right-click menu ▸ View (Backspace) that turns off the preview's adjustments, including the exposure mode and Shadows, clears manual exposure steps, returns the channel view to Color, cancels Pick Gray and restores white balance to As Shot (ADR 0027 A-Q3, W3-Q8, W4-Q5, W6-Q6). Added by T318, updated by T335, T347, T351 and T353 |
| – | Amount (%), Radius (pixels), Threshold (levels) | the unsharp mask's three values, the labels of the sliders in the section Sharpening: the strength in percent (10–300), the blur's radius in pixels (0.3–2.0) and the smallest difference, in levels of 0–255, that is sharpened (0–20) (ADR 0027 §3.3, W3-Q7); added by T317 |
| – | Shadows (Settings page section), Amount | the amount (0–100) of the lift of dark tones in the RAW preview, default 50 (ADR 0027 §3.4, W5-Q6). "Deep shadows" names the clipping marks. "Amount (%)" sets the strength of sharpening. The mode's menu item and mark are covered by T335. Added by T334 |
| – | Histogram scale, Scale, Standard, EV | Settings ▸ Marks and Histogram ▸ Histogram ▸ Scale sets the horizontal axis for the preview and inspector (ADR 0027 §4.7, T359). Standard (the default) shows the existing bins on the sRGB-like curve for RAW data, or the file's own 8-bit scale for JPEG and TIFF. EV shows stops below the white level, with a tick at each whole stop inside the axis. The deep-shadow level used by the displayed statistics sets the left edge. |

## 7. Recurring sentence parts

| Swedish | English |
|---|---|
| Kunde inte … / kunde inte läsas / sparas / skrivas | Could not … / could not be read / saved / written |
| … saknas | … is missing |
| … är för gammal (minst {v}) | … is too old (at least {v} is needed) |
| … har stannat / har stoppats | … has stopped |
| … kön är full | … queue is full |
| Läser … | Reading … |
| arbetare (Importarbetaren, metadataarbetaren) | worker → in the UI "the import" / "metadata writing" (G6) |
| Exif-läsaren, Förhandsvisningsarbetaren | in the UI "Exif reading", "thumbnail loading" (G6; added by T117) |

## 8. Owner decisions G1–G8 (approved as proposed, 2026-11-13)

- **G1, IPTC names:** show IPTC's official names exactly, or the short forms above? Proposal:
  the official name, except that " (legacy)" is left out, the contact fields are Email, Phone and
  Web URL, and `xmp:Rating` is "Rating". Reason: "(legacy)" only says that a newer structure
  exists (Location Created), which the user cannot act on; "Email address(es)" is long for a
  field holding one address. The full name can be shown as a tooltip.
- **G2, `xmpRights:Marked`:** "Copyrighted" (Lightroom and Photo Mechanic; ADR 0007 D6) or
  "Copyright Status" (Adobe Bridge)? Proposal: Copyrighted.
- **G3, rating −1:** "Rejected" (proposal; Lightroom's word) or "Reject"?
- **G4, marked and selected:** "mark" for the set (Mark All, Unmark All, Marked only) and
  "selected" only for the current image? Proposal: yes, as today's Swedish keeps them apart.
  The alternative "select" for the set (as in most programs) would need another word for the
  current image.
- **G5, spelling:** British (colour, centre) or American (color, center)? Proposal: American,
  the more common UI convention, and the spelling of the IPTC and Adobe names.
- **G6, the word "worker":** error texts name internal parts ("Importarbetaren har stoppat").
  Proposal: say what stopped for the user ("Import has stopped") instead of "worker".
- **G7, keyboard names:** Ctrl, Shift, Alt, Esc are already English; no change.
- **G8, where the glossary lives:** `docs/glossary.md` (this file), referred to by rule 13 and
  `AGENTS.md`, and kept up to date by every task that adds a UI term.

## 9. Follow-up

Tasks T116 (move the remaining hard-coded texts into the text modules), T117 (translate the text
modules and update the tests) and T118 (uniform English error messages in the lower crates).
There is no language choice in the program for now; Swedish may come back later as a second
language through the same text functions.
