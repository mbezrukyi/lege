# Book reader

A minimalistic, Vim-driven reader of EPUB and PDF books for Linux, built to be fast and light on memory.

## Language

**Book**:
A file the application opens to read, an EPUB or a PDF.

_Avoid_: Document, file

**Last book**:
The book the user read most recently. The application opens it when it starts with no file.

_Avoid_: Current book, previous book

**Recent books**:
The list of every book the user has opened, most recent first. It opens on a key over the page.

_Avoid_: History, library, switcher, pop-up

**Moved book**:
A book in recent books whose file is no longer at its saved path.

_Avoid_: Missing book, broken book

**File picker**:
The built-in list of folders and books, from which the user opens a book that is not in recent books.

_Avoid_: File browser, file dialog, tree

**Empty window**:
The window with no book in it, which shows only key hints. It appears when there is no last book.

_Avoid_: Start screen, welcome screen
