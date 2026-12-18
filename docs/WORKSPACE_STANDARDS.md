# Workspace Layout & Spacing Standards

Pedoman standardisasi tata letak (layout), skala spasi (spacing), ukuran kontrol, dan pengujian geometri (*rect testing*) untuk seluruh workspace editor di Mapveil (Enums, Tileset, Entities, Layers, Worlds).

Dokumen ini berfungsi sebagai acuan agar setiap pembuatan atau perombakan workspace baru menghasilkan tampilan yang konsisten, rapi, dan terkunci dari regresi visual.

---

## 1. Terminologi & Konsep Kunci

| Konsep | Penjelasan |
|---|---|
| **Design Tokens** | Nilai-nilai visual terpusat (angka margin, padding, tinggi kontrol) yang didefinisikan sebagai konstanta bernama (*named constants*), bukan *magic numbers* yang tersebar di kode. |
| **Spacing System** | Aturan skala jarak (padding, margin, item spacing) yang seragam di seluruh panel editor untuk menciptakan ritme visual (*visual rhythm*) yang seimbang. |
| **Layout Contract** | Kesepakatan batas geometri antarmuka (misal: panel kiri 260px, padding selalu 12px, kontrol input selalu mulai pada kolom `x` yang sama). |
| **Rect / Geometry Locking** | Pengujian headless otomatis (`Shape::Rect` dan `Shape::Text`) dengan toleransi presisi (0.5 px) untuk mencegah pergeseran layout akibat pembaruan kode atau perubahan gaya egui. |

---

## 2. Tabel Standar Metrik (Tokens)

Setiap workspace harus menggunakan nilai metrik yang konsisten:

| Token | Nilai | Penggunaan |
|---|---|---|
| `WORKSPACE_PADDING` | `12.0 px` | Padding / inner margin pada keempat sisi (kiri, kanan, atas, bawah) di panel kiri maupun panel detail. |
| `LEFT_PANEL_WIDTH` | `260.0 px` | Lebar tetap (*exact width*) panel daftar samping kiri. |
| `CONTROL_HEIGHT_COMPACT` | `28.0 px` | Tinggi elemen kompak: toolbar atas, kotak pencarian (*search box*), strip sub-tab, dan tombol footer. |
| `CONTROL_HEIGHT_FORM` | `32.0 px` | Tinggi elemen form standar: input teks (*TextEdit*), dropdown (*ComboBox*), chip tag, baris item/values, dan tombol "+ Add Value". |
| `FORM_LABEL_COL_W` | `110.0 px` | Lebar kolom label form. Memastikan kontrol input pertama pada setiap baris form mulai pada posisi horizontal (`x`) yang persis sama. |
| `ICON_BUTTON_SIZE_COMPACT` | `28.0 x 28.0 px` | Tombol ikon tier kompak (contoh: tombol kebab "⋮" di toolbar atas). |
| `ICON_BUTTON_SIZE_FORM` | `32.0 x 32.0 px` | Tombol ikon tier form (contoh: tombol export, tag "+", tag "⌄", tombol hapus / trash). |
| `ROW_LAYOUT_VALUES` | `height: 32px, padding_x: 0px, padding_y: 0px, handle: 20px, handle_gap: 8px, slot_gap: 8px, trailing: 32px, trailing_gap: 8px, row_gap: 8px` | Preset layout baris enum values / form item (pitch: 32 + 8 = 40 px). |
| `ROW_LAYOUT_CARD` | `height: 36px, padding_x: 11px, padding_y: 7px, handle: 16px, handle_gap: 12px, slot_gap: 8px, trailing: 20px, trailing_gap: 8px, row_gap: 5px` | Preset layout kartu daftar hirarki / panel kiri (pitch: 36 + 5 = 41 px). |

---

## 3. Aturan & Solusi Masalah Layout Egui

### A. Jebakan Padding Tombol Ikon (*Icon Button Padding Trap*)
* **Masalah**: Tema proyek (`theme::apply`) mengatur `button_padding = vec2(10.0, 4.0)`. Jika membuat tombol ikon dengan `ui.add_sized([28.0, 28.0], egui::Button::new(icon))`, egui akan menambahkan padding horizontal `2 * 10.0 = 20.0 px` ke lebar ikon (14 px), sehingga tombol melar menjadi **34x28 px** alih-alih 28x28 px. Hal ini menyebabkan baris toolbar melebar dan mendorong lebar panel utama.
* **Solusi**: Selalu bungkus tombol ikon bujur sangkar ke dalam `ui.scope` dengan `button_padding = Vec2::ZERO`, atau alokasikan dengan `allocate_exact_size` + `paint_icon`:
  ```rust
  let icon_btn = ui
      .scope(|ui| {
          ui.spacing_mut().button_padding = egui::Vec2::ZERO;
          ui.add_sized(
              [ICON_BUTTON_SIZE_COMPACT, ICON_BUTTON_SIZE_COMPACT],
              egui::Button::new(icon.rich(ui.ctx(), 14.0, t.ink_strong))
                  .fill(t.sunken)
                  .stroke(t.hairline())
                  .corner_radius(CornerRadius::same(3)),
          )
      })
      .inner;
  ```

---

### B. Gutter Scrollbar Mengurangi Lebar Baris (*Scroll Gutter Gaps*)
* **Masalah**: `ScrollStyle::thin()` memiliki default `floating_allocated_width = 6.0`. Saat daftar panjang dimasukkan ke dalam `ScrollArea::vertical()`, kartu di dalam daftar menjadi 6 px lebih sempit daripada input search di atasnya (muncul celah kanan 18 px alih-alih 12 px).
* **Solusi**: Setel `floating_allocated_width = 0.0` pada gaya scrollbar daftar tersebut:
  ```rust
  let mut scroll = egui::style::ScrollStyle::thin();
  scroll.floating_allocated_width = 0.0;
  ui.style_mut().spacing.scroll = scroll;
  ```
  *Catatan: Pastikan ikon paling kanan pada kartu (misal tombol kebab atau drag handle) berjarak minimal 10–11 px dari tepi kartu agar tidak tertutup indikator scrollbar tipis yang mengambang.*

---

### C. Kolom Label Form (*Form Label Column*)
* **Masalah**: Jika setiap kontrol diletakkan langsung setelah `ui.label(...)`, kontrol akan mulai pada posisi `x` yang berbeda-beda karena panjang teks label ("Enum Identifier" vs "Tileset:" vs "Tags:") tidak sama. Label yang lebih panjang dari kolom juga bisa menimpa kontrol di sebelahnya.
* **Solusi**: Selalu gunakan helper bersama `form_label` (atau `card_label` untuk kolom standar 110 px) yang mengalokasikan lebar kolom tetap dan membungkus teks maksimal 2 baris pada ukuran font 12 px:
  ```rust
  form_label(ui, "Values interface icons", FORM_LABEL_COL_W, t.ink_strong);
  ```
  *Aturan:*
  - Tinggi baris tetap `CONTROL_HEIGHT_FORM` (32 px); dua baris label (masing-masing 14 px) dipusatkan vertikal dan tidak menggeser posisi kontrol.
  - Teks yang masih melebihi 2 baris dipotong dengan elipsis `…` dan nama lengkapnya muncul sebagai tooltip saat hover.
  - Jangan memakai `ui.label(...)` mentah di kolom label form dengan lebar tetap; gunakan `form_label` agar tidak pernah meluber ke kontrol.

---

### D. Keselarasan Sub-Tabs dan Toolbar Atas
* **Masalah**: Tombol aksi utama di panel kiri (misal "+ New Enum") memiliki tinggi 28 px dan mulai pada `y = WORKSPACE_PADDING (12 px)`. Jika sub-tab di panel kanan menggunakan padding default yang menghasilkan tinggi 22 px pada `y = 15 px`, header kedua panel tampak tidak sejajar.
* **Solusi**: Strip sub-tab wajib memiliki tinggi `CONTROL_HEIGHT_COMPACT (28 px)` dan mulai pada `y = WORKSPACE_PADDING (12 px)` agar tepat sejajar dengan panel samping.
* **Editor tab parity (`dock_tab_header`)**: Workspace detail tabs visually mirror the central editor document tabs (`egui_dock`) while remaining click-only:
  - Tab bar fill `t.panel`, height `28 px`, zero radius, with a `1 px` `t.line` hairline under the remaining bar.
  - Content-sized tabs: width = `max(84 px, text width + 16 px)` (`8 px` horizontal padding), monospace `11 px` labels.
  - Fills/outlines: active `body_fill` + `t.accent`; hovered `t.sunken` + `t.line_strong`; inactive `t.panel` + `t.line`.
  - `1 px` inset outline (like `egui_dock`); the bottom stroke is erased with the tab fill so inactive tabs merge into the bar and the active tab merges into the panel body.
  - No drag/drop, reordering, close buttons, or tab context menus.

---

### E. Standar Input Teks (text_field: Slot Filling, Padding 8, Outline Preset)
* **Masalah**: Standar `TextEdit::singleline` di egui memiliki lebar bawaan 280 px (`text_edit_width`) dan perataan teks atas (`Align::TOP`). Hal ini menyebabkan text field tidak memenuhi lebar slot body/form, menyisakan celah kosong yang tidak rapi, teks tidak berada di tengah vertikal kontrol, serta memicu penggambaran garis batas ganda jika pemanggil menggambar bingkai sendiri.
* **Solusi**:
  1. **Lebar Penuh & Tinggi 32 px**: `text_field` selalu mengisi seluruh lebar yang tersedia (`width = ui.available_width()`) menggunakan `.desired_width(f32::INFINITY)` dan `.min_size(vec2(width, CONTROL_HEIGHT_FORM))`, kemudian dialokasikan dengan `ui.add_sized([width, CONTROL_HEIGHT_FORM], edit)`. Teks panjang (300+ karakter) di-clip dan tidak mengubah ukuran rect kontrol.
  2. **Padding 8 px & Vertikal Tengah**: Margin horizontal 8 px dan vertikal 0 px diletakkan langsung di dalam `egui::Frame` (`inner_margin(Margin::symmetric(8, 0))`) dipadukan dengan `.vertical_align(Align::Center)` sehingga titik tengah vertikal teks persis sama dengan titik tengah field (toleransi 0.5 px).
  3. **Preset Outline (FieldOutline)**: Garis tepi dikonfigurasi melalui preset `FieldOutline`:
     - `FieldOutline::None`: Tidak ada garis tepi saat normal.
     - `FieldOutline::Hairline`: Garis tepi 1.0 px (`t.hairline()`).
     - `FieldOutline::Color(Color32)`: Garis tepi warna 1.5 px (contohnya badge warna enum).
  4. **Tepat Satu Outline per Field**:
     - Status Error (`style.error` terisi): Menampilkan garis stroke `t.bad` (1.0 px) dan tooltip hover.
     - Status Fokus (`response.has_focus()`): Menampilkan garis stroke aksen `t.accent` (1.0 px).
     - Status Normal: Mengikuti preset `FieldOutline`.
     - Seluruh garis digambar di `response.rect` dengan radius sudut 3 px (`CornerRadius::same(3)`) dan `StrokeKind::Inside`. Pemanggil dilarang menggambar stroke tambahan di luar kontrol.

---

### F. Settings Workspace Navigation & Project Settings Contract
* **Sidebar grouping**: Settings categories render in two groups: `APPLICATION` (General, Appearance, Canvas & Controls, Keybindings, System & Storage) and `CURRENT PROJECT` (General, Defaults, Content, Advanced). Project categories are scoped to the active project and use the same row, icon, and search-matching treatment as application categories.
* **Detail header**: The Settings detail panel renders the shared `panel_header` (28 px, `t.sunken` fill, `1 px` bottom hairline). The active category label sits on the left and its description on the right; while a search query is active the header shows `Search Results` and the trimmed query instead.
* **Footer and reset**: Project categories show the project footer status (`settings.footer.project`) instead of the preferences persistence message. `RESET SECTION` is enabled only for resettable categories (`is_resettable()`); project Defaults resets via `UpdateProjectSettingsCommand`, while project General, Content, and Advanced are read-only or identity-only and disable the button.
* **No standalone Project Settings tab**: `DocKind::ProjectSettings` remains a command/console target but never creates a dock tab. Opening it (`open_document`, command focus, or `EditorEvent::OpenDocument`/`FocusDocument`) switches to `AppMode::Settings` and calls `SettingsViewState::focus_project()`, which selects `ProjectGeneral` when the current selection is not already a project category. `session.active_document` is not overwritten with `ProjectSettings`. The legacy `DocTabViewer` placeholder is a short moved-to-Settings notice without the icon gallery (the gallery now lives in `APPLICATION > Appearance`).

---

## 4. Pengujian Geometri / Rect Test (*Pixel Locking*)

Setiap workspace baru wajib dilengkapi tes integrasi headless (misalnya `tests/<workspace>_workspace_rects_test.rs`) untuk mengunci tata letak:

1. **Setup Headless**:
   - Pasang font dan tema proyek:
     ```rust
     let ctx = Context::default();
     mv_canvas::theme::install_fonts(&ctx);
     mv_canvas::theme::apply(&ctx, mv_canvas::theme::ThemeChoice::Dark);
     ```
   - Render pada resolusi target standar (1366x768) dan kondisi scrolling (misal: 12 item pada tinggi 500 px).
2. **Koleksi Shape**:
   - Ekstrak seluruh `Shape::Rect` dan `Shape::Text` dari `FullOutput.shapes`.
   - Bersihkan tekstur setelah frame selesai: `output.textures_delta.clear()`.
3. **Daftar Assert Wajib (Toleransi 0.5 px)**:
   - Panel kiri terisi tepat pada `0.0 .. LEFT_PANEL_WIDTH`.
   - Seluruh elemen kolom kiri (tombol atas, search box, kartu baris) membentang tepat pada `12.0 .. (LEFT_PANEL_WIDTH - 12.0)`.
   - Tombol-tombol ikon bujur sangkar tepat 1:1 sesuai tiernya (28x28 atau 32x32).
   - Tepi kartu detail sama dengan batas area konten (`(LEFT_PANEL_WIDTH + P) .. (SCREEN_WIDTH - P)`).
   - Seluruh baris kontrol form mulai pada posisi horizontal (`x`) yang identik.
   - Tombol footer dan tombol toolbar kanan merapat ke tepi kanan konten (`SCREEN_WIDTH - P`).

---

## 5. List Rows and Cards (Standard Baris & Kartu Daftar)

Komponen daftar yang dapat diurutkan ulang (*reorderable lists*) dan kartu baris menggunakan komponen bersama `reorder_list` dan `reorder_row` dengan dua preset tata letak resmi dari `workspace_metrics`:

### Tabel Perbandingan Preset Layout (Dimensi Hasil Ukur A0)

| Parameter | `ROW_LAYOUT_VALUES` (Baris Nilai / Form) | `ROW_LAYOUT_CARD` (Kartu Daftar Panel Kiri) | Catatan Geometri A0 |
|---|---|---|---|
| **Tinggi (`height`)** | `32.0 px` (`CONTROL_HEIGHT_FORM`) | `36.0 px` | Sesuai tinggi kontrol form vs tinggi kartu daftar panel kiri |
| **Padding Horizontal (`padding_x`)** | `0.0 px` | `11.0 px` | 10 px padding isi kartu + 1 px garis tepi (*inside stroke*) |
| **Padding Vertikal (`padding_y`)** | `0.0 px` | `7.0 px` | 6 px padding isi kartu + 1 px garis tepi (*inside stroke*) |
| **Lebar Handle Drag (`handle_w`)** | `20.0 px` | `16.0 px` | Ikon drag handle berada di `x: 23..39` (pusat `x = 31.0`, glif `x = 24.0`) |
| **Jarak Setelah Handle (`handle_gap`)** | `8.0 px` | `12.0 px` | Teks nama mulai persis di `x = 51.0` (12 panel pad + 11 card pad + 16 handle + 12 gap) |
| **Jarak Antar Slot Body (`slot_gap`)** | `8.0 px` | `8.0 px` | Jarak seragam antar elemen/slot di dalam body baris |
| **Lebar Elemen Trailing (`trailing_w`)** | `32.0 px` | `20.0 px` | 32 px untuk tombol hapus (`Trailing::Delete`), 20 px untuk kebab menu (`Trailing::Kebab`) |
| **Jarak Sebelum Trailing (`trailing_gap`)** | `8.0 px` | `8.0 px` | Tombol kebab berada di `x: 217..237` (pusat `x = 227.0`, glif `x = 221.5`) |
| **Jarak Antar Baris (`row_gap`)** | `8.0 px` | `5.0 px` | Diterapkan oleh `reorder_list` setelah menyetel `item_spacing.y = 0` |
| **Pitch Vertikal Total** | **40.0 px** (32 + 8) | **41.0 px** (36 + 5) | Jarak vertikal absolut antar titik awal baris berurutan |
| **Jenis Trailing** | `Trailing::Delete` (ikon Trash 32x32) | `Trailing::Kebab` (ikon Kebab "⋮" 20x20) | Opsi `Trailing::None` juga didukung |

### Ketentuan Rendering Baris & Kartu
- **RowFrame (Bingkai Baris)**: the Card preset always draws its outline; the Values preset has no row frame by design (each widget draws its own).
  Pada preset Card, kartu digambar dengan sudut melengkung 4 px (`CornerRadius::same(4)`). Kartu yang tidak dipilih (*unselected*) memiliki garis tepi `t.hairline().color` (1.0 px) dan kartu yang sedang dipilih (*selected*) digambar dengan garis tepi aksen `t.accent` (1.0 px). Pada preset Values, tidak ada pengisian latar atau garis tepi tingkat baris; setiap widget/kontrol menggambar bingkainya sendiri. Tombol hapus (`Trailing::Delete`) selalu berbingkai (`icon_button` 32x32 dengan fill sunken, stroke 1 hairline, dan radius 3).
- **Interaktivitas & Aksesibilitas**:
  Kartu yang dapat diklik (`clickable: true`) menampilkan kursor tangan pointer (`CursorIcon::PointingHand`) saat di-hover. Komponen mendukung navigasi keyboard penuh (Arrow Up/Down untuk memilih item, Enter untuk klik/aktivasi, dan Alt + Arrow Up/Down untuk memindahkan urutan).
- **Context Menu Klik Kanan**:
  Baik `reorder_row` maupun `reorder_list` mendeteksi klik kanan di seluruh area baris secara bawaan, termasuk saat kursor berada di atas widget anak (label, badge, ikon) yang menangkap klik. Guard `use_context_menu` (default `true`) tersedia sebagai properti komponen (`ReorderRowSpec::use_context_menu` dan `ListItem::use_context_menu`); setel ke `false` untuk menonaktifkan permintaan context menu lewat klik kanan pada item tersebut. Tombol kebab (`Trailing::Kebab`) tetap menjadi aksi eksplisit terpisah.
- **Larangan Menggambar Manual**:
  Pemanggil (*caller*) **TIDAK BOLEH** menggambar baris, garis tepi kartu, ikon drag handle, atau tombol kebab secara manual dengan `ui.painter()`. Semua dekorasi visual dan penanganan interaksi ditangani oleh `reorder_row` dan `reorder_list`.

---

## 6. Checklist Pembuatan Workspace Baru (New Workspace Checklist)

Setiap kali membuat workspace editor baru, ikuti checklist berikut:

> [!IMPORTANT]
> **A new workspace MUST use def_left_panel, reorder_list, and workspace_metrics; it MUST NOT define its own row drawing, card stroke, drag handle, or kebab code.**

- [ ] **Gunakan `def_left_panel`**: Panel daftar kiri wajib menggunakan fungsi bersama `def_left_panel` dari modul `shared::ui::def_workspace`.
- [ ] **Gunakan `reorder_list` & `reorder_row`**: Seluruh daftar yang memiliki urutan (baik kartu daftar panel kiri maupun baris nilai/properti di panel kanan) wajib dibangun di atas `reorder_list`.
- [ ] **Gunakan Token dari `workspace_metrics`**: Gunakan konstanta `ROW_LAYOUT_CARD`, `ROW_LAYOUT_VALUES`, `LEFT_PANEL_WIDTH`, `WORKSPACE_PADDING`, dan token standar lainnya. Dilarang menggunakan *magic numbers*.
- [ ] **Kunci Geometri dengan Rect Test**: Tambahkan tes integrasi headless (misalnya `tests/<name>_workspace_rects_test.rs`) yang memverifikasi tata letak pada resolusi 1366x768 dengan toleransi 0.5 px.
