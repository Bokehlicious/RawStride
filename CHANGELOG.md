# Changelog

What changes in each version of RawStride, written for its users. The form follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the version numbers follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html): while the first number is 0,
anything may change between versions, the files RawStride writes included.

Downloads are on the [Releases page](https://github.com/Bokehlicious/RawStride/releases).

## [Unreleased]

### Changed

- RawStride writes the XMP sidecars of RAW files itself, and ExifTool checks each one before it is
  put in place. Everything you did not change then stays exactly as it was in the file. A sidecar
  that RawStride cannot write is written by ExifTool, as before.

### Fixed

- Details that another program saved in a place, a person or an artwork, and that RawStride does not
  know, are no longer lost from a RAW file's sidecar when you change that entry or set a position.
  RawStride says what it kept. If it cannot be sure to keep such a detail, that change is not saved,
  and RawStride says so and why. In JPEG, TIFF and DNG files such details can still be lost.

## [0.13.0] - 2026-12-30

### Added

#### Folders

- Rename Folder…: in the File menu and the right-click menu of a folder in the tree, a folder tab,
  a favorite, a recent folder and a catalog folder on a connected disk. The new name is checked as
  you type, and Rename stays greyed with the reason while it is not allowed. Open tabs, favorites,
  recent folders, the import's folders and template, and the catalog follow the folder to its new
  name. If Windows refuses, nothing is changed and the status line and the Tasks list say why.
  Ctrl+Z (Edit ▸ Undo Move) renames the folder back, in the same undo list as image moves, and
  everything follows it back; while the catalog is checking that disk, Ctrl+Z says so and can be
  pressed again later.
- Move Folder To…: beside Rename Folder… in the same menus. A window offers your favorites and
  recent folders and a button for choosing any folder; a folder it cannot go to is greyed with the
  reason (the folder itself or one inside it, its current place, a memory card, a folder already
  holding one of that name, a folder reached through a link, another drive, which comes in a later
  version). The folder moves within the drive as a rename does: tabs, favorites, recent folders,
  the import's folders and the catalog follow, and Ctrl+Z moves it back.
- Folders can be moved by dragging in the library, within a drive: onto another folder in the
  tree, a favorite or a recent folder, or from one catalog folder to another. A line beside the
  pointer says where the folder goes or why it cannot go there. A closed folder opens when you
  hold over it for about a second, and the list scrolls near its edges. The move happens when
  you release, without a question; Esc cancels the drag, and Ctrl+Z moves the folder back.
- Delete Folder…: beside Rename Folder… in the same menus. A window counts what the folder holds
  (images, other files, subfolders and their size) and asks before the whole folder goes to the
  Recycle Bin, where Windows can restore it. Its tabs close, and it leaves the favorites, the
  recent folders and the catalog. A folder that cannot be restored from there, one in use, and
  Windows' own and your main folders (such as Pictures) are refused with the reason.
- A folder whose name ends in a dot or a space (from a NAS or a Mac, for example), and a folder
  inside one, cannot be renamed, moved, moved into or deleted in RawStride, which says why:
  Windows could take the folder beside it instead.
- A folder that is gone from its disk says "(not found)" in the library's Catalog section, and
  Remove from Catalog… in its right-click menu takes it and its subfolders out of the catalog,
  after a question that says how many images go. Nothing on the disk changes, and a folder on a
  disk that is not connected is left alone.

#### Catalog

- Collections: a section below Catalog in the library's Catalog mode, with your smart collections
  and the number of images in each. The plus sign on its heading makes one: a name, and rules of
  which an image must match all, any or none. A click opens a tab with the images that match, and
  the tab and the number follow the catalog. A rule can ask for a folder or a disk, and follows when
  RawStride renames or moves the folder. Save as Smart Collection…, in the Catalog menu and in
  View ▸ Filter, makes one of what a tab is searched and filtered by. Edit… and Remove… are in a collection's right-click
  menu; removing a collection removes no image.
- Collections can lie in groups, and groups in groups. The plus sign on the heading Collections now
  opens a menu with New Smart Collection… and New Group…, and Rename… is in a group's right-click
  menu. A collection's group is chosen in its window; another one there moves the collection.
  Move to Group… in the right-click menu of a collection and of a group moves it, a group with
  everything in it. Remove… on a group removes the group alone: the collections and groups in it
  move up one level, and no image is removed.

#### Interface

- An "×" at the right end of the preview's top line closes the preview with the mouse, as G does;
  its tooltip names the key.

#### Map and location

- A second box under the map, "Show only images in the map area": the filmstrip holds only the
  images whose place is seen on the map, and follows when you drag, zoom or resize it. Ticking it
  unticks "Show only images without a position". Marked images and the current image stay so when
  they leave the area.
- Edit ▸ Match GPX Track… gives images positions from GPX files, by the time each was taken: the
  marked images or all shown. The window shows the tracks and the images on a map, and counts those
  that get a position and those that do not, with the reason. You choose the time zone of images
  without one, the longest gap in the track, whether images that have a position are left as they
  are, and whether the altitude goes along. Write {n} Images writes the positions while you go on
  working; Tasks and the status line show how far it is, and Stop in Tasks ends it. When it is
  done, a window says how many images got a position, how many were left as they were and which ones
  failed; if you have gone to another tab, it waits until you are back. An image that could not be
  written is listed in Tasks too. Mark Written Images in that window marks exactly the images that
  got a position, so that Remove Position can take it away from them again; those that the tab does
  not show, for example because of a filter, are not marked, and the window says how many they are.

### Changed

#### Interface

- The metadata of Canon CR3 files is read faster, most on a hard disk: only a few megabytes of each file are
  read instead of most of it. It shows in the metadata window, the info panel, the filter and the catalog.
- A tab of the catalog, a search in it, an image's details and a value list of "Filter…" no longer wait while
  the images of a smart collection are counted. The number beside a collection can come a little later.

#### Map and location

- A right-click on a pin or a circle on the map no longer changes the marking when other images are
  marked: a short menu offers Set Position for Marked, which gives the marked images the pin's
  place, and Mark Images Here. With no image marked, the current image counts as the marked one,
  also in the menu off a pin.
- Delete in the Map view says in its question how many of the images are not shown in the filmstrip
  under the map, when one of the boxes there is ticked.

### Fixed

#### Interface

- The RAW/JPEG button in the status bar, the R key and View ▸ RAW ↔ JPEG are off while the current
  image is a JPEG or TIFF file, which is always shown as itself; the button's tooltip says why. The
  mode chosen for RAW files is kept.
- Rating, turning, or moving thousands of marked images to `_picked` or `_rejected` no longer stops
  the window for seconds.
- A filter with File Name as its only row now shows every image whose name matches. Images that the
  program had not read anything from yet were left out.
- The metadata window and the info panel no longer wait until a whole folder has been read, which could
  take long in a large folder of JPEG, TIFF or DNG files.
- While the metadata window waits for its values, the catalog stops reading from the disk the image is on. It
  goes on by itself afterwards.
- Thumbnails, the histogram, capture times and the images beside the current one also wait until the metadata
  window has its values or is closed. The image in the preview does not wait.

#### Saving

- Two changes to one image are saved one after the other also when its folder is spelled with
  different upper and lower case, such as `D:\Photos` and `d:\photos`; before, one of them could be
  lost.
- A star key saves only the stars, and a colour label key only the label. Before, the other of the two was
  saved as RawStride showed it, so what another program had set since the folder was read was lost.
- Undoing a rejection (X) gives back the image's stars also when X was pressed before the folder had been
  read, and leaves a label that was set after it.
- An XMP file that another program saves while RawStride writes it is no longer overwritten: RawStride starts
  over from the new file, so both changes are in it. If the file changes again or is removed, nothing is
  saved and a message says so. A version replaced in the very last moment is kept beside the XMP file,
  and the message names it, also at the next start if RawStride was cut off in the middle.
- When another program has changed an XMP file during RawStride's write, the stars, the label, the turn and
  the capture time shown are read again from the file.
- Changing a list in the metadata window, such as the keywords, keeps what another program has added to it
  while the window was open, and does not bring back what that program removed.
- A keyword that another program has saved only in its list of hierarchical keywords stays there when the
  keywords are changed in RawStride. One that you remove or rename still goes from both lists.
- An empty entry in a list, such as the keywords, no longer makes the entries before it disappear when the
  list is changed. Empty entries are not saved.

#### TIFF files

- A damaged or specially made TIFF that says it is enormous no longer closes RawStride: it gives an
  error message, as other files that cannot be read. The limit of 4 GB now counts all the memory an
  image needs, so a 16-bit color TIFF over about 470 megapixels is refused, also when the PC has the
  memory.

## [0.12.0] - 2026-12-20

### Added

#### Map and location

- The Map view: View ▸ Map, the key T or the Contact Sheet | Map switch in the command bar shows
  a folder or catalog tab's images as pins on a built-in world map in the contact sheet's place,
  with nearby images gathered into numbered circles. The wheel zooms, dragging pans, and +, − and
  Show All sit at the top left, also before any image has a position. The current and marked
  images are coloured on the map, and the map follows when you step to an image outside it.
- Which images the map shows: images on a disk that is not connected, files without metadata
  support and exports are left out and counted. A folder tab reads the positions while the map is
  shown; a catalog tab has them already, also for images on a disk that is not connected. The
  status line says how many images have a position, and each tab keeps its own map and place on
  it. The map stays smooth over a catalog of 500,000 images; right after the shown images, their
  order or a position changed, a click or right-click on it does nothing until it has caught up,
  in under a second.
- Clicking on the map: a click on a circle marks its images (Ctrl+click adds or removes them) so
  the usual keys act on them, and the marking carries over to the contact sheet; a double click
  zooms in on a group or opens the preview of a single image.
- Setting a position on the map: a right-click on the map off a pin gives the place to the marked
  images with Set Position for Marked. One image without a position is written at once;
  otherwise a question asks first, with a box for leaving images that already have another
  position as they are. Tasks shows the progress and any file that failed, and each pin moves as
  its file is written.
- A filmstrip under the map shows the tab's images, each with a mark for whether it has a
  position; clicks and the arrow keys work in it as in the contact sheet, and "Show only images
  without a position" leaves only those in the strip. The strip has the preview filmstrip's scroll
  bar. Images dragged from that strip and dropped on the map get the position where they are
  dropped, also on a pin: the marked images when the dragged one is marked, otherwise only that
  one, as with Set Position for Marked; Esc cancels the drag.
- With Settings ▸ Map set to the street map, the Map view and the Location section's small map
  show OpenStreetMap's street map over the built-in map, and the Map view zooms in to street
  level. The map is light in both themes, a little darker in the dark one. Tiles are kept on disk,
  so places seen before show without a connection; while tiles cannot be fetched, a line in the
  map's corner says so and the built-in map shows where a tile is missing. The attribution in the
  bottom right corner opens OpenStreetMap's copyright page.
- The inspector and the preview's right column have a Location section, collapsed by default: a
  small map with a pin where the current image was taken, its coordinates and altitude, and
  whether the position is the camera's or was added. An image on a disk that is not connected
  shows the catalog's coordinates. Show on Map, or a click on the small map, opens the Map view
  with the image's pin in view; Copy puts the coordinates on the clipboard. While the next
  image's position is read, the section keeps its height, so the column does not jump.
  Remove Position, there and in the right-click menu of the filmstrip under the map and of a
  pin, removes an added position after a question; the camera's position is never changed.
  Set on Map…, there for an image without a position, opens the Map view, where a click sets
  where the image was taken; Escape cancels.

#### Metadata window

- The metadata window shows and edits the image's position under Location Created: a Position
  line with latitude and longitude (decimal degrees or degrees, minutes and seconds) and an
  Altitude line in metres. Removing or changing the places keeps the position, Paste All Fields
  gives the position only to an image without one, and Apply to All Marked gives it to the other
  marked images after a confirmation that says how many already have another position and
  offers to leave their positions as they are. Each image keeps its own position: Apply to All
  Marked and Paste All Fields do not give other images the coordinates and altitude of the image
  they came from, Apply to All Marked, Paste All Fields and a metadata template with a place,
  such as a city (at an import too), do not copy the camera's position into Location Created
  (it stays in the camera's own GPS fields), and Copy from Location Created does not copy the
  coordinates and altitude, which the window does not show, into Location Shown in the Image. An
  altitude below sea level in Location Created or Location Shown in the Image is written as
  below sea level.

#### Catalog tabs

- Settings ▸ Catalog says when the editor profiles have changed since the catalog folders were
  last checked, and that Catalog ▸ Update Catalog finds the edit files and exports again.
- With an editor profile set, a catalog tab shows the edit marks on its thumbnails and the
  inspector's Edits as a folder tab does, also for images on a disk that is not connected, and
  Shift+R shows each image's own export. They show what the catalog found when it last checked
  the folder. An export is kept under its original there too, also one in a subfolder, and View ▸
  Show Exports as Own Images shows the exports again.
- With an editor profile set, the thumbnails of a folder tab and a catalog tab in the contact
  sheet and the filmstrip show the finished picture: an image's export whose saved original file
  name names the image is shown in its cell, and the hover text of its edit marks names the
  export. In a catalog tab this also works for images on a disk that is not connected, from the
  export's thumbnail stored in the catalog. The preview still shows the original until Shift+R.
  View ▸ Show Exports on Thumbnails, on by default, turns this off. Rotating an image whose
  thumbnail shows its export turns the original only, and the status line says so.

#### Camera files

- Canon CR3 files are shown, imported, rated and deleted like the other RAW files: thumbnails and
  the preview come from the camera's own images, the info panel shows camera, lens, capture time
  and exposure, and stars, colour labels and other metadata go to an XMP sidecar next to the file.
  The CR3 file itself is never changed.

### Changed

#### Map and location

- A position that another program has saved in an image's XMP GPS fields (`exif:GPS*`, in the
  sidecar for a RAW file) is now read, before the one in Location Created and the camera's own.
  The catalog reads its images with a position again once for this, those on a disk that is not
  connected at the first check after it is back. An older RawStride cannot open the catalog
  afterwards.

#### Catalog tabs

- The catalog keeps track of each image's edit file and export as the editor profiles under
  External Programs describe them, and reads the exports it already holds again once for this.
  An older RawStride cannot open the catalog afterwards.
- A catalog tab lists every hit, not only the 10,000 newest; All Photos shows the whole archive,
  and the status line no longer says "Showing N of M images". The arrow keys, Page Up, Page Down,
  Home and End move through All Photos' contact sheet as quickly as in a folder tab, also over
  500,000 images.
- A catalog tab follows the catalog without F5: newly indexed images appear in their place and
  removed ones leave, while the marked images, the current image and the scroll position stay.
- Catalog ▸ Search the Catalog switches to Catalog and puts the cursor in All Photos' search box,
  carrying over the shown tab's search text, instead of opening a new catalog tab.

#### Folders and Catalog modes

- With the catalog on, the library has a switch Folders | Catalog at its top. Folders shows the
  folders, favorites and recent folders with their folder tabs; Catalog shows only the Catalog
  section with its catalog tabs. Each keeps its own tabs, and the switch waits while a move, a
  delete or an import runs, or while the catalog cannot be used. View ▸ Folders and View ▸ Catalog
  do the same, also with the library column hidden. RawStride starts in the mode last chosen,
  in Catalog with All Photos, unless a folder was opened or something else was started first.
- An image's right-click menu has Show in Folders in a catalog tab (it was Go to Folder) and
  Show in Catalog in a folder tab: each switches to the other mode and opens the image's folder
  there with the image current. In All Photos, a month or another catalog tab that is not the
  image's own folder, the right-click menu also has Show Folder in Catalog: it opens the image's
  folder as a catalog tab with the image current and shows the folder in the library, also for a
  disk not connected.
- In Catalog, a folder or an image opened with File ▸ Open Folder… or dropped on the window opens
  as its folder's catalog tab when it lies in a catalog folder (an image current, in the
  preview); anything else switches to Folders and opens there. In Catalog, Import… opens the
  import window without leaving Catalog. An import into a catalog folder stays in Catalog and
  opens Last Import, which fills as the images are copied; any other import switches to Folders
  and opens its folders there, as before.

#### Deleting images

- Deleting many images reads each folder once for the confirmation, and on an NTFS drive once
  for a run of deletes in the same folder, so a delete of thousands of images in one folder no
  longer reads that folder again for every image. When a folder cannot be read for the
  confirmation, each of its images says so. The confirmation names at most ten of the image
  files of the same name that go along and says how many more there are, and its other checks
  no longer slow down with thousands of images.
- Image ▸ Delete Rejected Images also works in a catalog tab, on all the tab's images (in All
  Photos the whole archive). The confirmation says how many images in how many folders; images on
  a disk that is not connected and missing images are left out. A RAW+JPEG partner that the tab
  does not show is checked in the catalog, and the image is kept when the partner is not rejected.
- A delete larger than the drive's Recycle Bin is refused as a whole before the confirmation, and
  the status line names the drive and both sizes, so a large delete no longer pushes older items,
  or images from earlier in the same delete, out of the Recycle Bin for good.

#### Interface

- The progress bars in the Tasks area, for an import and for the catalog, are thinner.
- The preview's filmstrip has a thin scroll bar along its lower edge, as the contact sheet has, which
  can be dragged when the images do not fit; the wheel scrolls the strip as before.
- The import window's Folder Template and File Name Template fields are wider, so a longer
  template fits.
- The interface is built on a newer version of egui (0.38.1) and looks as before; the highlight
  of a panel's resize line now fades in briefly instead of appearing at once.

### Fixed

#### Catalog tabs

- The program no longer stands still for some seconds when Catalog ▸ Update Catalog finishes: the
  missing thumbnails are now counted in the background.
- A file that goes away while its thumbnail is being made no longer keeps that thumbnail: a
  catalog tab marks the image as missing, and another file that later comes under the same name
  in a folder tab shows its own picture instead of the old one.
- Writing metadata in a catalog tab (for example Apply to All Marked) is as quick as in a folder
  tab: the catalog no longer reads the images from the same disk while they are being written, but
  takes in the new values a few seconds after the writes end.

#### Interface

- All Camera Data no longer shrinks to one line while the next image's camera data is read: it keeps
  its height, so a column scrolled to its end does not jump.
- The import window no longer jumps while you type: an error line under a field stays until the
  next check of the form, instead of disappearing at each key press and coming back.

## [0.11.0] - 2026-12-12

### Added

#### Catalog: setting up and reading

- The first part of a catalog across folders, off by default: Settings ▸ Catalog turns it on and
  chooses the catalog folders, refuses a folder inside another, offers to replace the folders
  under a new one, and can set a damaged catalog file aside and start a new, empty catalog.
- The catalog reads its folders' images at each start, after Save adds a folder, and on Catalog ▸
  Update Catalog; Catalog ▸ Read Every Image Again… reads them all again. The Tasks list shows the
  progress with Pause and Resume, and Settings ▸ Catalog shows how many images each folder has.
- An import into a catalog folder adds its images to the catalog as they are copied.
- While you work in a folder on a disk the catalog is reading, the catalog waits, so the folder
  stays quick; it goes on by itself a few seconds after you stop.
- The catalog follows RawStride's own changes to images in its folders: metadata written, images
  moved to another folder (and moved back by Undo) and images deleted to the Recycle Bin.
- When another program adds, changes or removes images in a folder you have open inside a catalog
  folder, the catalog follows at once, without Update Catalog.
- The catalog counts a file whose content is not an image (for example a text file named `.jpg`)
  among the images it could not read.
- The catalog keeps a small thumbnail of each image and makes it again only when its file is
  damaged. A catalog tab shows it at once, before the file's own thumbnail is ready, and the
  Missing tab shows it under the word "Missing"; Settings ▸ Catalog shows how much space the
  thumbnails take.

#### Catalog tabs and search

- Catalog ▸ Search the Catalog (Ctrl+Shift+K, also straight from the search box) opens a catalog
  tab that searches every catalog folder as you type, with the search box, the star and label
  filter, "Filter…", the sort and F5. A catalog tab lists at most the 10,000 newest hits by
  capture time, in the chosen sort order, and the status line says how many were found in all
  when there are more.
- In a catalog tab each image shows its folder under its name, the inspector shows the whole
  folder path, and Go to Folder in the right-click menu opens the image's folder.
- A catalog tab works like a folder tab for ratings, labels, metadata, Move to Picked, the reject
  move, Undo Move and Delete; a batch of marked images may span several folders, and moved or
  deleted images leave the tab's list at once.
- In a catalog tab, the "is one of" lists of Filter… count each value over the tab's folder, month
  or other selection, and over the whole catalog in Catalog and All Photos, so spelling variants
  stand out; in every tab, a list of more than 30 values gets a box that narrows it.
- A catalog tab also lists the images on disks that are not connected, marked "Offline", with the
  catalog's thumbnail in the cell, the preview and the compare view, and the disk and folder in
  the inspector. Ratings, metadata, moves, deletes, "Open in" and the other commands leave them
  untouched: the status line says how many were skipped, or "Volume not connected."

#### The library's Catalog section

- A Catalog section first in the library, when the catalog is on: All Photos by year and month,
  No Capture Date, Last Import, Missing and Could Not Be Read with their counts, and the catalog
  folders under each disk, also for a disk that is not connected. Its rows look and work like the
  folder tree's, with disk and folder icons; a click anywhere on a row opens the matching tab.
- The Catalog section lists the disks in drive-letter order, as the Folders tree does, a disk
  that is not connected by the letter it last had, and a removable disk with its own icon. It
  sorts folders without regard to capitals, and Refresh shows a disk's new name or letter.
- A click on a catalog folder in the Catalog section opens a catalog tab of the images in that
  folder and in every folder below it, on a connected disk as well as on one not connected.
- A month clicked again in the Catalog section lists that month again: its tab gets the month's
  capture date condition back and keeps its other filter conditions. Without that condition, for
  example after Show All, the tab is named All Photos.
- When a catalog folder was moved or renamed on its disk outside RawStride, its row says "(not
  found)", and Locate Folder… in the row's right-click menu tells the catalog where the folder is
  now. The images keep what the catalog knows about them and are not read again; only changed
  and new files are.
- When a disk was formatted and restored, or replaced by a new one with the same files, This
  Volume Moved to… in the right-click menu of the old disk's row, shown when that disk is not
  connected, tells the catalog which disk has the files now. RawStride first looks for the
  catalog's images there and asks before it changes anything in the catalog.

#### Missing images

- In a catalog tab, an image whose file was deleted outside RawStride shows "Missing" in its cell
  and in the preview when its thumbnail or preview cannot be read, and the catalog records it as
  missing.
- In a catalog tab, a rating, a metadata write, "Open in", a move or a delete that finds an
  image's file gone marks the image Missing. An image already marked Missing is not written: the
  status line says so, and in a batch the other images are written.
- In a catalog tab, the inspector and the metadata window say when an image is marked Missing. An
  image whose file is back loses the mark as soon as its thumbnail is shown, or after F5.
- Catalog ▸ Remove from Catalog… (also in the right-click menu of the Missing tab) removes missing
  images from the catalog after a question naming the count: the marked ones, or every image the
  Missing tab shows. Nothing on the disk changes.

### Changed

- The import dialog remembers its Folder Template and File Name Template after RawStride is
  restarted, as it does "Copy new images only" and the metadata template.

### Fixed

- Updated serde_json to 1.0.157, which fixes a crash on deeply nested JSON (RUSTSEC-2026-0650).
- Closing a tab no longer holds the window for several seconds when the open tabs hold many images.
- The zip and the installer include ExifTool 13.68 instead of 13.64, a security update of ExifTool.

## [0.10.0] - 2026-12-05

### Added

- An "Open in" program's line in `settings.txt` can carry an editor profile: an edit file rule and
  an export rule after the path. The edit file's suffix is added to the companion suffixes, and
  Save in the Settings window keeps the profile.
- Settings ▸ External Programs shows each program's Edit File and Export rules, with the reason
  under a rule that is not valid (Save stays greyed until it is fixed), and a button that fills in
  the DxO PhotoLab profile.
- With an editor profile set, a thumbnail in the contact sheet and the filmstrip shows whether its
  image is edited, exported, or has an export older than its edit, with an explanation when the
  pointer is over the marks. The marks follow new edit files in an open folder, and View ▸ Edit
  Marks on Thumbnails turns them off.
- With an editor profile set, the inspector has a section Edits after Info: for the current image,
  each program's edit file and export with the times they were changed, and a warning when the
  export is older than the edit.
- With an editor profile set, an export in the image's folder is no longer a thumbnail of its
  own: it is kept under its original, and the counts, Select All, the filter and Delete Rejected
  Images leave it out. An export whose saved original name names another file is shown as an image
  of its own and gets no mark. View ▸ Show Exports as Own Images shows the exports again.
- In the preview and the compare, Shift+R shows each image's export in place
  of the original, with the same zoom, and the status line names the export and its program.
  Ratings, labels and the metadata still belong to the original. Show Export turns off when the
  preview closes.
- Help ▸ Check for Updates… asks GitHub whether a newer RawStride has been published and links to
  its release page. Settings ▸ General has "Check for updates at startup" (off by default; at most
  once a day), which shows a newer version in the status bar. Nothing is downloaded or installed.
- Show Crop (Shift+C) shows the crop that DxO
  PhotoLab has saved for an image: a frame over the whole image with the outside dimmed, in the
  preview and on both sides of the compare.
- Olympus and OM System ORF files now show their embedded preview, and Canon CR2 files their
  full-size preview instead of only the small thumbnail. Some older ORF files are not covered.
- In the metadata window, a greyed "Apply to N Marked" button names the fields with an error in a
  tooltip, for example "Correct the error in Date Created first."

### Changed

- Preview commands, including RAW ↔ JPEG, have moved from the menu bar to the image's right-click menu ▸ View in the preview and on both sides of the compare.
- The camera's brightness (Shift+B) is now worked out from the RAW file's embedded JPEG, so the
  RAW view's middle tones match the camera's JPEG for every RAW format with a usable embedded
  JPEG, ARW and RW2 included; the file's own value is used only when the JPEG gives none.
- The Camera Brightness tooltip names the source of the exposure value and explains why an
  embedded JPEG could not provide one.

### Fixed

- RawStride retries for about a second when a DNG, JPEG or TIFF is briefly locked during a metadata write.
- A complete ORF file is no longer reported as "RAW data is missing or damaged" in RAW mode.
- Between 50 % and 100 %, an image only somewhat larger than the screen (for example a small TIFF)
  now drags smoothly after its first drag or after the view has stood still for a second, instead
  of standing still at every drag until the mouse pauses.
- With Show Export on, the preview and the compare show an export written again under the same
  name within a few seconds, keeping the zoom, instead of its old picture until Reload Folder.

## [0.9.0] - 2026-12-01

### Added

- White balance in the preview for RAW files: W turns auto white balance on and off, and View ▸
  White Balance, also in the preview's right-click menu, chooses As Shot, Auto White Balance,
  Daylight (LibRaw) or one of the file's own presets. Pick Gray (Shift+W, or the same menus) sets
  the balance for the current image from one click on a neutral gray area. A mark in the preview
  shows the choice, and the histogram and overlays stay as shot. Reset Adjustments (Backspace)
  returns to As Shot.
- Settings → Marks and Histogram has a section Marks: the clipping level (90–100 %) and the deep-shadow
  level (5–12 EV below the white level) for RAW files, and the focus marking's threshold. The
  lines under the histogram name a level that is not its default.
- The section Marks in Settings → Marks and Histogram also chooses the colours of the clipped highlights,
  the deep shadows and the focus marking, each from eight named colours (by default red, blue
  and green).
- A section Histogram in Settings → Marks and Histogram chooses the histogram's scale: Standard, as
  before, or EV, which shows the stops below the white level down to the deep-shadow level, with
  a line at each whole stop.
- Show Focus Point (Shift+E, in the View menu) draws the camera's focus point on the image in the
  preview and on both sides of the compare, for Sony ARW and JPEG files: the camera's own frame,
  or a small square of a fixed size for a point without a size. Its colour is chosen in Settings →
  Marks and Histogram → Marks (red by default), and a short line says when a file has no focus
  point or it could not be read.
- A section All Camera Data in the inspector and in the preview's right column lists every tag
  the file holds, by group, with a search box and Copy, which puts the shown rows on the
  clipboard. It is collapsed at first and needs ExifTool.
- Info, in the inspector and the preview, shows Exposure Compensation (in EV, after ISO) and
  Image Size (last, the size stored in the file).
- Info, in the inspector and the preview, shows the camera's Serial Number after Camera when the
  file has one, and the filter's Camera tells two bodies of the same model apart by the number in
  parentheses, for example "FUJIFILM X-T30 (9BQ04387)".
- Image ▸ Adjust Capture Time… corrects the capture time of the chosen images, for one camera or
  several: by a shift, or from the known time of the current image, with an optional time zone. A
  list shows the old and new times before anything is written, the changes run in the background,
  and a summary names the images that were not changed, with Try Again for those that failed. It
  needs ExifTool.

### Changed

- A fresher look: a darker dark theme, softer borders in both themes, smaller corners, more space
  between rows and in buttons, and bolder section titles. Text fields, check boxes and radio
  buttons keep a clearly visible frame, and the labels before fields and buttons are centred
  with them.
- The contact sheet's cells are softer, the cell under the pointer is a step lighter, and the
  frames of marked and current images are wider, in the filmstrip too.
- In the inspector and the preview's right column, Info and the metadata values show each label and
  its value on one row; in a narrow column the label stays above its value.
- The left column's folders and drives have icons, in Folders, Favorites and Recent.
- In View ▸ Filter, the frames of the radio buttons and check boxes stay under the pointer, when
  pressed and with the keyboard focus, in the accent colour as elsewhere.
- The date variables and the Date Created suggestion now use the capture time in the image's XMP
  (for a RAW file, in its sidecar) when there is one, instead of the camera's Exif time.
- Sort by capture time and the filter's Capture Date also use the capture time in the image's XMP
  when there is one, and wait until it has been read.
- Taken in Info shows the capture time in the image's XMP when there is one, with "(corrected)" and
  the camera's own time in a tooltip when the two differ.
- The Settings window lists its pages in a menu on the left, shows each section in a card with
  the labels in a column of their own, and opens wider. Marks and Histogram is a page of its own,
  and Restore Defaults on Preview or on Marks and Histogram resets only that page.
- Normal text uses the font Inter, which reads more clearly at small sizes than the earlier light
  font.
- The left column's sections (Folders, Favorites, Recent, Tasks) each have a band with "+" or
  "−" to open or close them; Refresh and Clear Recent Folders are on the "…" menu of their band.
  The folder tree and the folder lists use rows of the column's whole width, which can also be
  reached and opened from the keyboard.
- The inspector's and the preview column's sections, and the metadata window's, have the same
  bands as the left column.
  "Favourites" is now spelt "Favorites", and a recent folder's right-click menu also has Add
  to Favorites.

### Fixed

- The capture time of a DNG that stores it in its first IFD, such as the Xiaomi 17 Ultra's, is
  read from there instead of from the embedded preview, which could be a second later.
- The date variables and the Date Created suggestion read the capture time of a DNG that stores
  it in its first IFD.
- A JPEG from a Xiaomi 17 Ultra can be rotated and its Exif fields written; the write was refused
  before.

## [0.8.0] - 2026-11-27

### Added

- A "Filter…" window (View ▸ Filter ▸ Filter…, Ctrl+Shift+F, or the button after the search box
  in the command bar): conditions on the file name, the camera, lens, focal length, aperture,
  exposure time, ISO, capture date, file type and IPTC fields, such as "ISO ≥ 1600" or "Keywords
  is one of …"; an image is shown when it meets every condition. For "is one of", the window
  lists the folder's own values with the number of images for each, read while it is open. The
  button shows how many conditions are on, and View ▸ Filter ▸ Show All removes them too.
- A channel view in the preview: View ▸ Channel, or N and Shift+N, shows the red, green or blue
  channel, or the luminance, as gray, in RAW and JPEG mode and on both sides of the compare. A
  mark ("R", "G", "B" or "Lum") shows it; Reset Adjustments (Backspace) returns to color.

## [0.7.0] - 2026-11-26

### Added

- Exposure and shadows for RAW images in the preview, for the session only, never saved in the
  images: Ctrl+↑ and Ctrl+↓ (View ▸ Exposure) brighten or darken in steps of ⅓ EV from −2 to
  +3 EV, Shift+Backspace resets them, B turns on auto exposure from the RAW histogram and
  Shift+B the camera's own brightness value; O (View ▸ Show Shadows) lifts the dark tones by the
  amount set on the Settings page Preview. Marks at the bottom right show them; in the compare
  both sides follow. If one of these keys was assigned to another action in your keyboard
  shortcuts, that action goes back to its default key.
- Buttons −, A and + after USM in the status bar: − and + make the RAW preview darker or
  brighter by ⅓ EV, and A turns auto exposure on and off.
- The setting Auto exposure at start (Settings ▸ Preview ▸ Exposure), on by default: auto
  exposure is on when RawStride starts; B still turns it off for the session.
- A search box in the command bar (Ctrl+F): it shows only the images whose file name or IPTC
  text (title, description, keywords, creator, place and the like) holds every word typed. Each
  folder tab keeps its own search, the status bar counts the images still being read, and View ▸
  Filter ▸ Show All empties the search too.

### Changed

- Stepping to another image is quicker with fine details on or between 50 % and 100 %: the
  view still being made of the image left is stopped instead of finished.
- Between 50 % and 100 %, the first drag of an image no longer stands still once the view has
  rested for a second.

## [0.6.0] - 2026-11-25

### Added

- Fine details (D, View ▸ Show Fine Details): below 50 %, RAW views are made from the
  full-resolution rendering; a "Fine" mark at the bottom right shows it is on. If D was assigned
  to another action in your keyboard shortcuts, that action goes back to its default key.
- Sharpening (U, View ▸ Show Sharpening, or the "USM" button beside the RAW/JPEG control above
  the preview): at every zoom level, the preview is shown with an unsharp mask, never saved in
  the images; its amount, radius and threshold are set on the new Settings page Preview, and a
  "USM" mark at the bottom right shows it is on. Reset Adjustments
  (Backspace, View ▸ Reset Adjustments) turns fine details and sharpening off. If U or Backspace
  was assigned to another action in your keyboard shortcuts, that action goes back to its
  default key.

### Changed

- Views below 100 % are reduced with a sharper filter.
- Stepping to the next image at a zoom level between 50 % and 100 % is quicker: the images
  around the current one are prepared at that zoom level.
- Dragging the image at a zoom level between 50 % and 100 % is smoother after the first drag on
  an image: a larger area around the visible part is then prepared at that zoom level.

## [0.5.0] - 2026-11-24

### Added

- Every release also has an installer, `RawStride-<version>-windows-x64.msi`: it installs
  RawStride for the current user, without administrator rights, with a Start menu shortcut;
  uninstall it in Installed apps, which keeps your settings.

## [0.4.0] - 2026-11-24

### Added

- Text fields in the metadata window can hold variables that become each image's own value when
  it is saved: `{date}`, `{year}`, `{month}`, `{day}`, `{time}` (from the capture time), `{make}`,
  `{model}`, `{name}` (the file name without its extension) and `{folder}`. Headline
  `{date} {name}` applied to many marked images gives each its own date and name. Write `{{` or
  `}}` for a brace. An unknown variable is shown as an error before anything is saved; an image
  without a capture time is not saved when a date variable is used, while the others are.
- File ▸ Metadata Template… opens a window to fill in a metadata template, with a check box
  per field (only the checked fields are kept) and a + box on lists such as Keywords to add
  the template's entries instead of replacing the image's. Templates are saved and loaded as
  XMP files.
- The metadata window has Load Template… and Save as Template… buttons: Load Template… puts
  a template file's fields into the form as unsaved changes and names what it could not load;
  Save as Template… saves the fields the window shows as a template file.
- The right-click menu on images has an Apply Template submenu, listing the saved templates and
  Choose File…: after one question the chosen template is written to the marked images (or the
  clicked one), with its progress in the status bar.

### Changed

- The import dialog's IPTC Template fields, their modes and the "Clear fields?" question are
  replaced by a Metadata Template row with Choose…, Edit… and None; Choose… also opens the chosen
  template in the template window. The chosen template file is remembered and read when the
  import starts: a file that is gone, cannot be read, has no field or has an unknown variable
  stops the import before anything is copied. Variables are filled with each image's own values,
  and the notices of the template's writes (for example a text cut to IIM's limit) are listed in
  the import's summary. Use for This Import in the template window changes the import's template
  for this import only, without saving the file.
- A metadata template's list with its + box checked (such as Keywords) is no longer written to an
  image whose IIM and XMP values of that list disagree: the list is left as it was and named in
  the import's summary, as the metadata window does.
- The Settings page Keyboard Shortcuts is a table with the columns Action, First Key and Second
  Key, whose headings stay at the top while the rows scroll. The Action column's width is changed
  by dragging the line beside its heading and is kept between sessions; a long name is cut and
  shown whole on hover.
- The metadata window shows its sections in two columns when it is wide enough, and opens wide
  enough for them when the program window allows; narrowed, it shows one column.

## [0.3.0] - 2026-11-22

### Added

- Settings has the pages General, External Programs and Metadata Window. On Metadata Window
  you choose which sections and fields the metadata window shows, and in which order; what is
  hidden is shown read-only under Other Metadata, and Copy All Fields and Paste All Fields
  take only what is shown. Restore Defaults brings back the full form.
- The keyboard shortcuts can be changed on the Settings page Keyboard Shortcuts: each action has
  two keys, each set with Change and removed with Clear, and Restore Defaults brings back the
  defaults. A key that is taken or fixed is refused. The menus and buttons show the keys you
  chose, and only changed keys are saved, in `keys.txt` beside the settings.
- Companion File Suffixes on the Settings page General: the suffixes of the companion files that
  move with an image (`dop, pp3, on1` when empty).

### Changed

- The Settings window opens larger, in the middle of the program's window, and can be resized by
  its edge; every page scrolls, with Save and Cancel always at the bottom. Its size is not kept:
  each opening starts at the default size.

- An import opens each destination folder in its own tab as soon as its first image is in place
  with the template, behind the import dialog, and the tab fills while the import goes on; the
  first folder's tab is active, and each later folder's tab is made active when it opens if you
  have not moved. The import writes the template image by image, so its progress shows only the copy.
  Thumbnails already shown no longer flicker when a tab's files change.
- A rating, a turn or an edit applied to several images, and the import's template, are
  written by up to four ExifTool processes at once, so a batch is saved several times as
  fast. Each file is still written and checked on its own.
- The zip includes ExifTool 13.64 instead of 13.59.
- RawStride now needs ExifTool 13.64 or later to save ratings and metadata (12.67 before);
  with an older ExifTool it still reads them and tells you at start.
- Saving metadata to a TIFF or DNG is faster: the IIM checksum is written in the same step as
  the rest, and the written copy is still refused unless its checksum is current.
- A written TIFF or DNG with one more ExifTool validation warning than the original is now
  always refused; before, one more warning was allowed when the write created the file's
  Photoshop block, which ExifTool 13.64 does without a new warning.
- Saving metadata to a DNG is faster: when the DNG has an image data hash, the written copy's
  RAW data is checked by that hash alone, without opening it with LibRaw; its previews are
  still compared.

### Fixed

- The list of images in the import dialog no longer disappears and comes back while you type
  in the IPTC template, so the window no longer jumps. While a template or path is changed,
  the last list stays, dimmed, until the new one is ready.

## [0.2.0] - 2026-11-21

### Added

- An image whose XMP says it is turned (`tiff:Orientation` in a RAW's sidecar, or in the XMP of a
  DNG, JPEG or TIFF) is shown turned in the preview and the contact sheet.
- Rotate Left (Ctrl+←) and Rotate Right (Ctrl+→) in the Image menu turn the marked images, or
  the current one, 90° at a time. The turn is shown at once and saved: for a RAW file in its
  XMP sidecar, for a DNG, JPEG or TIFF in the file's own orientation tag. The pixels are never
  changed.
- File ▸ Reload Folder (F5) lists the folder again and reads every image's rating and metadata
  anew; new files are placed in the chosen order, and the current image, the marks, the filter
  and the place in the contact sheet are kept.
- Four buttons on a thumbnail in the contact sheet, shown while the pointer is over it: Rotate
  Left, Rotate Right, Metadata… and Preview. View ▸ Buttons on Thumbnails turns them off.
- With the image in the metadata window marked and two or more images marked, Previous, Next
  and Save and Next step only between the marked images.
- A folder open in a tab follows what other programs do in it: new images appear in the
  contact sheet (under a filter or a rating order once their rating is read), removed ones
  go, and the status line says how many. A tab not shown follows when it is shown again. The
  thumbnail of an image still being copied in is shown whole once the copy has ended.

### Changed

- The Label submenu now comes right after the Rating submenu, in the Image menu and in the
  right-click menu on images.

### Fixed

- Turning a JPEG from a Sony ILCE-1, or writing its Exif fields, no longer fails with a refused
  write.

## [0.1.0] - 2026-11-20

The first release, for Windows 10 and 11 (x64), as a portable zip. RawStride copies photos
from a memory card to a destination and an optional backup, with folder and file name
templates; shows them in a contact sheet and a fast loupe (RAW files from their embedded
preview or rendered with LibRaw, colour managed); sets star ratings, reject and colour
labels in XMP the way other photo programs read them; and edits IPTC metadata (Core and
Extension in XMP, and the older IIM), into an XMP sidecar for a proprietary RAW file and
safely into DNG, JPEG and TIFF files. Folders open in tabs, with filters and multiple
selection; images can be moved, deleted to the Recycle Bin and opened in another program.
ExifTool and the Microsoft Visual C++ runtime are included; the program is not signed yet.

[Unreleased]: https://github.com/Bokehlicious/RawStride/compare/v0.13.0...HEAD
[0.13.0]: https://github.com/Bokehlicious/RawStride/compare/v0.12.0...v0.13.0
[0.12.0]: https://github.com/Bokehlicious/RawStride/compare/v0.11.0...v0.12.0
[0.11.0]: https://github.com/Bokehlicious/RawStride/compare/v0.10.0...v0.11.0
[0.10.0]: https://github.com/Bokehlicious/RawStride/compare/v0.9.0...v0.10.0
[0.9.0]: https://github.com/Bokehlicious/RawStride/compare/v0.8.0...v0.9.0
[0.8.0]: https://github.com/Bokehlicious/RawStride/compare/v0.7.0...v0.8.0
[0.7.0]: https://github.com/Bokehlicious/RawStride/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/Bokehlicious/RawStride/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/Bokehlicious/RawStride/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/Bokehlicious/RawStride/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/Bokehlicious/RawStride/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/Bokehlicious/RawStride/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/Bokehlicious/RawStride/releases/tag/v0.1.0
