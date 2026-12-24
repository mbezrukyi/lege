# Lege

A minimalistic, Vim-driven reader of EPUB books for Linux, built to be fast and light on memory.

## Language

### Books

**User**:
The person who reads books with the application.

_Avoid_: Reader

**Book**:
An EPUB file the application opens to read.

_Avoid_: Document, file

**Reflowable book**:
A book made of text that the application breaks into lines and pages itself, to fit the window and the text size.

_Avoid_: Flowing book, normal book

**Fixed-layout book**:
A book whose maker gave every page a fixed size and every picture and word an exact position on it, as in a comic or a picture book. The book says so itself.

_Avoid_: Pre-paginated book, picture book, comic

**Reading order**:
The list inside a book that names its files in the order they are read.

_Avoid_: Spine, itemref list

**Chapter**:
One entry of the reading order.

_Avoid_: Section, spine item, document

**Empty chapter**:
A chapter that gives nothing to show on a page: no text and no picture that the application can show.

_Avoid_: Blank chapter, blank page, chapter with nothing to show

**Content**:
A chapter in the application's own words: boxes that hold boxes or lines of text and pictures, list items and tables, each with the space, the size and the look that its book gives, computed from its CSS. It holds no HTML and no CSS.

_Avoid_: Document, tree, markup, DOM

**Blank line**:
A line that shows no text, a line of spaces or a lone line break, that the book puts between two blocks of text, to set apart an example, a stanza or a scene.

_Avoid_: Empty line, spacer, gap, scene break

**Horizontal rule**:
A thin line that the book draws across its block between two blocks of text, most often between two scenes.

_Avoid_: Rule, divider, separator, scene break

**Page break**:
A point in a chapter where the book asks that what follows start at the top of a new page.

_Avoid_: Forced break, new page, section break

**Inline picture**:
A picture that stands in a line of text as a letter does, beside words or beside another picture.

_Avoid_: Inline image, symbol, glyph

**Floated picture**:
A picture that the book sets at the left or the right side of the text, so that the lines beside it are shorter and run down its other side.

_Avoid_: Float, side picture, wrapped picture

**Floated text**:
Text that the book sets at the left or the right side of the other text, so that the lines beside it are shorter and run down its other side, such as a large first letter, the number of a note or a side note.

_Avoid_: Float, drop cap, sidebar

**Painted picture**:
A picture that the book draws behind the words of a box as a part of its look, such as a bullet, a pattern or a sign. It is no part of the text: no cursor stands on it, and no copy holds it.

_Avoid_: Background image, background picture, decoration

**Brought font**:
A font whose file is inside the book, for the text that the book sets in it. It is never a choice in the settings, and other books don't see it.

_Avoid_: Embedded font, book font, web font

**Own size**:
The width and height that the file of a picture brings, before the book or the page changes them.

_Avoid_: Natural size, intrinsic size, real size

**Description**:
The words that a book gives for a picture, to stand in its place in a copy and when it cannot be shown.

_Avoid_: Alt text, alternative text

**Last book**:
The book the user read most recently. The application opens it when it starts with no file.

_Avoid_: Current book, previous book

**Saved state**:
What the application writes to disk to remember about each book between runs, such as its place and marks. The settings are not part of it.

_Avoid_: State, session data, history

**Recent books**:
The list of every book the user has opened, most recent first. It opens on a key over the page.

_Avoid_: History, library, switcher, pop-up

**State mark**:
The small sign at the end of a row of recent books that shows how far the book is read: an empty ring, a ring filled to the percent, a check mark, or a dashed ring for a moved book.

_Avoid_: Progress icon, badge, status

**Moved book**:
A book in recent books whose file is no longer at its saved path.

_Avoid_: Missing book, broken book

**Damaged**:
Said of a book, or of its table of contents, that the application cannot show because the file holds a mistake or lacks a part. What still shows in spite of a mistake is not damaged.

_Avoid_: Broken, corrupt, invalid

**Fingerprint**:
A short value computed from a book's content, by which the application recognises the book after its file moves.

_Avoid_: Hash, checksum, id

**File picker**:
The built-in list of folders and books, from which the user opens a book that is not in recent books.

_Avoid_: File browser, file dialog, tree

### The page

**Window**:
The application's rectangle on the screen, in which the book shows. It shows exactly one page.

_Avoid_: Viewport, screen, view

**Empty window**:
The window when no book is open, which shows only key hints.

_Avoid_: Start screen, welcome screen

**Page**:
The unit in which a book is read: one screen of text, laid out for the window and the text size.

_Avoid_: Screen, sheet, slide

**Page end**:
A place in a chapter where one page stops and the next one goes on. The application chooses it, except where the book has a page break.

_Avoid_: Page bottom, page boundary

**Laid-out book**:
A book broken into pages for the window, the text size and the settings of the moment.

_Avoid_: Paged book, pagination, page cache

**Column**:
The one centred block of text on a page. Its width is a setting, counted in characters, and the rest of the window beside it stays empty.

_Avoid_: Text block, text area, line width

**Line**:
One row of text that the application breaks from one block, such as a paragraph, a table cell or a side note. Lines of different blocks can stand side by side.

_Avoid_: Line box, visual line, screen line

**Text direction**:
The way a text runs, from left to right as English or from right to left as Hebrew and Arabic. The book sets it, and it decides at which side a line, its indent, the marker of a list and an entry of the table of contents start.

_Avoid_: Direction alone, writing direction, base direction

**Marker**:
The bullet, number or letter that stands before an item of a list, at the side where its text starts. The book chooses its kind, or none.

_Avoid_: Bullet, list symbol, counter, label

**Text size**:
The size of the body text of a book, which the user chooses and which holds for all books. Every other size on the page is counted from it, and so is a length that a book gives in `em`.

_Avoid_: Font size, zoom, scale

**Place**:
A point in a book that the application can return to. The reading position, a mark and an entry of the jump list each hold one, and it stays the same when the pages change.

_Avoid_: Location, offset, page number

**Theme**:
One set of colours for the page and the interface. The first version has a light theme and a dark theme.

_Avoid_: Colour scheme, night mode, skin

**Accent**:
The one colour of a theme that marks what the user acts on, the current match, the cursor, the selection and link labels, and how far a book is read, the state mark.

_Avoid_: Highlight colour, primary colour

### Moving through a book

**Table of contents**:
The list of a book's chapters and of points inside them, taken from the file, from which the user jumps to one.

_Avoid_: Index, outline, TOC

**Jump list**:
The places the user left by a jump, in order, through which the user goes back and forward.

_Avoid_: History, back stack

**Mark**:
A place in a book that the user saved under a letter, to jump back to it later. Marks are kept for each book.

_Avoid_: Bookmark, quickmark

**Match**:
A run of characters of the book that equals the searched text.

_Avoid_: Hit, result, occurrence

**Current match**:
The match the user was last taken to. It is drawn in the accent.

_Avoid_: Selected match, active match

**Link label**:
The letters shown after a link while the user follows links from the keyboard. Typing them follows that link.

_Avoid_: Hint, tag

**Book edge**:
The edge of a box, drawn as the whole book from its start to its end. It has one piece for each entry of the table of contents, or for each chapter when the book has none, as long as the text up to the next one.

_Avoid_: Book strip, progress bar, border, frame, timeline

**Position box**:
The box that shows where the user is in the book: the percent, the chapter and the book edge. While the application waits for the letter of a mark to jump to, it lists the marks in place of the percent and the chapter.

_Avoid_: Status bar, status line

### Keys and modes

**Mode**:
A state of the application in which the keys have their own meaning. There are five: normal mode for reading, visual mode, command mode while the command box takes text, box mode while a box is open, and link mode while link labels show.

_Avoid_: State, context, layer

**Visual mode**:
The mode in which a cursor sits on a letter or a picture of the page and Vim motions select what to copy.

_Avoid_: Selection mode, caret mode

**Session**:
What one window is doing while it runs: its book, the place, the mode, the open box and the pending key. It lives only as long as the window.

_Avoid_: Reader, state, context

**Pending key**:
A key that waits for a second key, such as `m` before the letter of a mark.

_Avoid_: Prefix, partial command, key sequence

### Boxes

**Box**:
A list or panel that opens over the page and dims it, such as recent books or the table of contents.

_Avoid_: Pop-up, dialog, overlay, modal

**Command box**:
The small box at the bottom centre where the user types a command or a search, and where the application shows a message or an error.

_Avoid_: Bottom line, status line, command line, prompt

**Settings box**:
The box in which the user sees the settings and changes them.

_Avoid_: Preferences, options, settings screen

**Tab**:
One of the groups of settings in the settings box, such as Letters or Page. One is open at a time.

_Avoid_: Section, category, panel

**Specimen**:
The part of the settings box that shows each change of a setting at once. Most often it holds a piece of the open book, and for the fonts of code and of the interface it holds code and a piece of the interface.

_Avoid_: Sample, preview

**Keys box**:
The box that lists the keys of the current mode and what each one does.

_Avoid_: Help, cheat sheet

### Settings

**Config file**:
The file that holds the settings and the colours of the themes. The application saves each changed setting in it, and the user can edit it by hand.

_Avoid_: Configuration, rc file, preferences

**Setting**:
A value that the user chooses to change how the application looks or lays out every book, such as the reading font, the text size or the theme.

_Avoid_: Option, preference, parameter

**Interface scale**:
A percent by which everything but the page grows or shrinks together: the text, the rows and the icons of the interface.

_Avoid_: Zoom, interface text size

### Testing

**Test book**:
A small book that we write ourselves to test one case, such as a chapter that cannot be read or a nested table of contents. It lives in the repo.

_Avoid_: Fixture, sample, test file

**Reference book**:
A real public-domain book on which the performance targets are measured. There are two, a novel and a collected works, and they live outside the repo.

_Avoid_: Benchmark book, sample book

**Corpus**:
The collection of books that people usually read, in the files that their publishers, authors, libraries and stores give out, whole or as excerpts, kept outside the repo, on which the application is run to find books it handles badly.

_Avoid_: Sample set, test set, library

**Excerpt**:
A book that holds only the opening of another book, given out free so that people can try the whole one.

_Avoid_: Sample, preview

**Logic test**:
A test that calls the code with no window, such as one that breaks a chapter into lines.

_Avoid_: Unit test

**Window test**:
A test that runs the whole application in a window that exists only in memory, sends it keys and reads the state or the drawn page.

_Avoid_: Integration test, UI test

**Display test**:
A test that starts the real application on a headless X11 or Wayland display, presses keys and takes a screenshot.

_Avoid_: End-to-end test, system test

**Scenario**:
One fixed list of keys on one reference book with one number at the end, such as the time of a page turn. Performance is measured and profiled by scenarios.

_Avoid_: Benchmark, case
