# MeliLang — Runtime dan CLI v0.1.0

**Status:** Draft
**Component:** Interpreter (`src/interpreter/`), Diagnostik (`src/diagnostic.rs`), Driver (`src/driver.rs`), CLI (`src/cli.rs`)

---

## 1. Alur

```
source → tokenize → parse → check (nama, lalu tipe) → interpret
```

Tiga tahap pertama menghasilkan error sebelum program berjalan. Interpreter hanya menerima program yang lolos `check`. Karena itu error tipe tidak diperiksa lagi saat berjalan; kondisi yang seharusnya mustahil dilaporkan sebagai `internal error` (bug di `meli`, bukan di program pengguna).

## 2. Command line

```
meli check <file.mlg>   Memeriksa program tanpa menjalankannya
meli run <file.mlg>     Memeriksa program, lalu menjalankannya
meli help               Bantuan
meli version            Versi
```

`check` yang berhasil mencetak `no errors found in <file>` ke stdout. `run` tidak menjalankan apa pun bila ada error compile.

| Kode keluar | Arti |
|---|---|
| 0 | Berhasil |
| 1 | Error compile (lexer, parser, semantic, type), atau file tidak dapat dibaca |
| 2 | Error runtime |
| 64 | Penggunaan salah (command tidak dikenal, jumlah file tidak tepat) |

Output program (`show`) ke stdout. Semua pesan error ke stderr.

## 3. Format error

```
error: expected f32, found i32 (there is no implicit conversion between i32 and f32)
 --> main.mlg:3:15
  |
3 | let x: f32 be 1
  |               ^
```

- Label `error` untuk error compile dan `runtime error` untuk error runtime.
- Lokasi `file:baris:kolom` dimulai dari 1. Kolom dihitung per karakter, bukan per byte.
- Tanda `^` menggarisbawahi seluruh span. Span yang melintasi beberapa baris hanya menggarisbawahi sisa baris pertama; span kosong tetap diberi satu `^`.
- Tab pada baris source disalin ke baris penanda agar tetap sejajar.
- Setelah error compile, `meli` mencetak ringkasan `found N error(s) in <file>`. Error runtime tidak punya ringkasan. Diagnostik berlabel `note` (misalnya "too many errors") tidak dihitung.
- Lexer dan parser melaporkan semua error sintaks yang dapat mereka temukan (paling banyak 20, lalu satu `note`). Name resolution dan type checker baru berjalan bila sintaks benar, karena statement yang rusak tidak ada di program. Semantic dan type checker melaporkan semua errornya.

## 4. Nilai runtime

| Nilai | Tipe MeliLang |
|---|---|
| `I32` | `i32` |
| `F32` | `f32` |
| `Bool` | `bool` |
| `String` | `String` |
| `Char` | `char` |
| `Array(Rc<Vec<Value>>)` | `Array[T, N]` |
| `Range { start, end }` | hasil `a..b` |
| `Unit` | hasil fungsi tanpa `returns` |

### 4.1. Format `show`

| Nilai | Contoh output |
|---|---|
| `i32` | `42`, `-7` |
| `f32` | selalu dengan titik desimal: `1.0`, `0.001`, `0.33333334`, `10000000000.0`; nilai khusus `inf`, `-inf`, `NaN`, `-0.0` |
| `bool` | `true`, `false` |
| `String`, `char` | apa adanya, tanpa tanda kutip; escape sudah diterjemahkan (`\n` menjadi baris baru) |
| array | `[1, 2, 3]`; elemen `String` dan `char` diberi tanda kutip di dalam array: `["a", "b"]`, `['x']`; array bersarang `[[1, 2], [3, 4]]` |
| range | `0..3` |

Setiap `show` diakhiri satu baris baru.

## 5. Semantik

### 5.1. Aritmetika

- `i32` memakai aritmetika berpengecekan. Overflow pada `+ - *`, negasi (`-(-2147483648)`), dan `-2147483648 / -1` adalah `IntegerOverflow`. Pembagian atau modulo dengan nol adalah `DivisionByZero`.
- `/` dan `%` pada `i32` membulatkan ke arah nol: `-7 / 2` menghasilkan `-3`, `-7 % 2` menghasilkan `-1`.
- `f32` mengikuti IEEE 754: `1.0 / 0.0` menghasilkan `inf`, `0.0 / 0.0` menghasilkan `NaN`, dan `NaN` tidak pernah sama atau terurut terhadap nilai apa pun.

### 5.2. Operator logika

`and` dan `or` adalah short-circuit: sisi kanan tidak dievaluasi bila sisi kiri sudah menentukan hasil. Jadi `false and 1 / 0 is equal to 0` menghasilkan `false` tanpa error.

### 5.3. Urutan evaluasi

Operan dan argumen fungsi dievaluasi dari kiri ke kanan. Nilai sebuah deklarasi dievaluasi sebelum namanya dibuat.

### 5.4. Scope

- Scope mengikuti susunan teks source, bukan urutan pemanggilan. Tubuh fungsi melihat scope tempat fungsi didefinisikan, bukan scope pemanggilnya; variabel milik pemanggil tidak pernah bocor ke fungsi yang dipanggil.
- Setiap cabang `when`, setiap iterasi `repeat`, dan setiap pemanggilan fungsi memiliki scope baru. Variabel yang dideklarasikan di dalam loop dimulai dari awal pada tiap iterasi.
- `set` mengubah variabel terdekat dengan nama itu.
- Fungsi dideklarasikan di awal blok tempat ia didefinisikan, sehingga dapat dipanggil sebelum definisinya.

### 5.5. Kontrol alur

- Statement tingkat atas berjalan berurutan dari atas ke bawah. Tidak ada fungsi `main`.
- `repeat for each i in a..b` menjalankan `i` dari `a` sampai `b - 1`. Range kosong (`a >= b`) tidak menjalankan badan loop. Batas range dievaluasi sekali, sebelum loop mulai.
- `return` mengakhiri fungsi dari kedalaman blok atau loop mana pun.
- `break` mengakhiri perulangan terdalam, dan `continue` melanjutkan ke putaran berikutnya. Pada `repeat for each` atas range atau array ia melanjutkan ke elemen berikutnya; pada `repeat while` kondisi dievaluasi lagi. Keduanya dapat berada di dalam `when` atau `otherwise` dan berpindah ke atas melalui blok-blok itu hingga mencapai perulangan. Perulangan range tetap lazy, jadi `break` pada `0..2000000000` selesai seketika. Name resolution menjamin keduanya tidak pernah keluar dari fungsi; bila terjadi, itu adalah `internal error`.

### 5.6. Pemanggilan fungsi

- Kedalaman panggilan bersarang dibatasi **1000**. Panggilan ke-1001 yang bersarang adalah `StackOverflow`, dan pesannya menunjuk ke panggilan itu.
- Program berjalan di thread dengan stack 256 MB, sehingga batas 1000 tercapai jauh sebelum stack sebenarnya habis. Rekursi tak berujung menghasilkan error runtime, bukan crash.

### 5.7. Keterbatasan yang diketahui

- **Konstanta atau fungsi dipakai sebelum didefinisikan saat berjalan.** Fungsi dapat dipanggil sebelum definisinya, tetapi konstanta `define` baru ada setelah barisnya berjalan. Memanggil fungsi yang memakai konstanta sebelum baris `define` konstanta itu dieksekusi menghasilkan `UninitializedName`. Name resolution tidak mendeteksinya karena memeriksa teks, bukan urutan eksekusi.
- Belum ada operasi folder atau penghapusan file. Fungsi bawaan: `length`, `text`, `ask`, `to_i32`, `to_f32`, `read_file`, `write_file`, `append_file`, `file_exists`, `append`, `split`, `join`, `lines`, `read_lines`, `write_lines`, `some`, `none`, `ok`, `fail`, `is_some`, `is_none`, `is_ok`, `is_fail`, `unwrap`, `unwrap_or`, `error_of`, `try_...`, `first`, `last`, `pop`, `zeros`, `ones`, `transpose`, `sum`, `relu`, `exp`.

### 5.8. Array

- **Semantik nilai.** `let b be a` dan pengiriman argumen menyalin array secara logis. Secara internal memakai `Rc` dengan copy-on-write (`Rc::make_mut`), sehingga membaca tidak menyalin dan `set b[0] to 1` tidak mengubah `a`.
- **Batas indeks.** `xs[i]` dan `set xs[i] to v` memeriksa `0 <= i < panjang`; di luar itu adalah `IndexOutOfBounds` (exit code 2). Indeks dievaluasi sebelum nilai pada `set`.
- **Iterasi.** `repeat for each x in xs` memegang array saat loop mulai, sehingga mengubah `xs` di dalam badan loop tidak memengaruhi iterasi (snapshot). Loop atas range tetap lazy dan tidak pernah membentuk daftar, sehingga `0..2000000000` tidak menghabiskan memori.
- **Kesamaan.** `==` dan `!=` membandingkan elemen demi elemen.
- **`length(xs)`** menghasilkan `i32`.

### 5.8c. List

- Representasi runtime sama dengan array (`Value::Array`, `Rc` copy-on-write); perbedaannya hanya di type checker. Semantik nilai, batas indeks, iterasi snapshot, kesamaan, dan format `show` sama dengan 5.8.
- **`append(xs, v)`** mengubah list di tempat lewat `Scope::update` tanpa menyalin bila tidak ada salinan lain (`Rc::make_mut`), sehingga loop `append` linear. Panjang maksimum 10.000.000 elemen (`MAX_LIST_ELEMENTS`); lebih dari itu adalah `ListTooLong`.
- **`split(s, sep)`** memecah di setiap kemunculan `sep` (`split("", ",")` memberi `[""]`); `sep` kosong adalah `EmptySeparator`. **`lines(s)`** memakai `str::lines`: memecah di `\n`, membuang `\r` sebelum `\n`, tidak menambah elemen kosong setelah baris baru terakhir, dan teks kosong memberi list kosong. Hasil melebihi batas elemen adalah `ListTooLong`.
- **`join(list, sep)`** menggabung; hasil dibatasi 16 MB (`StringTooLong`).
- **`read_lines(path)`** sama dengan `lines(read_file(path))` (batas 16 MB). **`write_lines(path, list)`** menulis tiap elemen diikuti `\n`, menimpa file; list kosong menghasilkan file kosong.

### 5.8c-2. Operasi list lain

- Target yang diubah dievaluasi sebagai tempat: indeks dihitung dari kiri ke kanan, lalu argumen lain, lalu list diubah di tempat (`Scope::update`, `Rc::make_mut` di tiap tingkat), sehingga salinan lain tidak ikut berubah. Indeks luar yang salah adalah `IndexOutOfBounds`.
- `remove_at` dan `insert_at` memakai indeks `0..length` dan `0..=length`; di luar itu `IndexOutOfBounds` (list tidak berubah). `try_remove_at` mengubah kegagalan itu menjadi `none`. `insert_at` pada list penuh adalah `ListTooLong`.
- `contains` dan `index_of` memakai kesamaan nilai yang sama dengan `is equal to`; `contains` pada `String` mencari substring (string kosong selalu ada).
- `slice(x, a, b)` memerlukan `0 <= a <= b <= length` (karakter untuk `String`); selain itu `InvalidSlice`. Hasilnya salinan baru.

### 5.8c-3. Urut, balik, gabung

- `sort` memakai pengurutan stabil menaik: `i32` numerik, `String` dan `char` menurut titik kode, `f32` numerik dengan `NaN` dianggap lebih besar dari semua angka. `reverse` membalik di tempat. Keduanya mengubah list lewat tempat (copy-on-write), sehingga salinan lain tidak berubah.
- `extend(xs, ys)` mengevaluasi `ys` lebih dulu (jadi `extend(xs, xs)` menggandakan isi) dan menolak hasil yang melebihi 10.000.000 elemen dengan `ListTooLong` tanpa mengubah `xs`.
- `sorted` dan `reversed` membuat list baru dari list atau array.
- `Array[List[T], N]` memakai representasi yang sama (`Value::Array` bersarang); `append(a[i], v)` mengubah list ke-`i` di tempat dan tidak mengubah salinan `a`.

### 5.8c-4. Fungsi sebagai nilai (Tahap 20)

- `Value::Function(name)` menyimpan hanya nama. Karena semua fungsi didefinisikan di tingkat atas, pemanggilan mencari definisinya lewat `Scope::get_function`, yang melewati variabel bernama sama. Memanggil nilai fungsi dan fungsi bernama memakai jalur yang sama (`call_function`), termasuk batas kedalaman 1000. `show` mencetak `<function nama>`.
- `sort_by` menghitung kunci tiap elemen sekali, lalu mengurutkan stabil menurut kunci (f32: `NaN` terakhir). `sort_with` memakai merge sort buatan sendiri yang stabil dan tidak panic bila pembanding tidak konsisten (hasil urutannya saja yang tidak bermakna); error runtime di dalam fungsi menghentikan pengurutan dan list tidak berubah. Versi di tempat mengurutkan salinan lalu menuliskannya kembali, karena fungsi pengguna berjalan di tengah pengurutan.
- `sum` list `i32` memakai penjumlahan bertanda dengan `IntegerOverflow`. `sum` list kosong adalah `EmptySum`: interpreter tidak membawa tipe, jadi tidak dapat memilih antara `0` dan `0.0`. `min`/`max` mengabaikan `NaN` kecuali semua `NaN`. `count(String, "")` adalah `EmptySearch`. `unique` membandingkan dengan kesamaan nilai (kuadratik; `NaN` tidak sama dengan `NaN`, jadi semua `NaN` dipertahankan).

### 5.8c-5. Lambda dan closure (Tahap 21)

- Mengevaluasi lambda menghasilkan `Value::Closure`: kunci lambda (alamat nodenya di AST) dan salinan nilai setiap variabel atau konstanta luar yang disebut badannya (parameter dan fungsi tidak disalin; fungsi dicari lewat nama). Node lambda dicatat di scope global (`Scope::register_lambda`) karena `Value` tidak membawa lifetime AST.
- Memanggil closure membuat scope baru di bawah scope global, mengisinya dengan nilai salinan lalu parameter, dan mengevaluasi badan. Variabel pemanggil tidak terlihat. Kedalaman panggilan dihitung seperti fungsi biasa (batas 1000).
- Karena nilai disalin saat pembuatan, mengubah `var` sesudahnya tidak berpengaruh pada closure, dan setiap putaran loop membuat closure sendiri.
- `map`, `filter`, `reduce`, `min_by`, `max_by` memanggil fungsi untuk tiap elemen dari kiri ke kanan; error runtime menghentikan program. `min_by`/`max_by` memilih kunci terbaik pertama dan mengabaikan kunci `NaN` kecuali semuanya `NaN` (lalu elemen pertama).

### 5.8c-6. Lambda berblok, lambda bernama, dan fungsi list baru (Tahap 22)

- Memanggil closure berbadan blok menjalankan pernyataannya di scope panggilan dengan `exec_block`: `Flow::Return` menjadi hasil, `Flow::Normal` menjadi `nothing`. `return` hanya keluar dari lambda itu. Salinan variabel tangkapan berada di scope perantara di atas scope parameter, sehingga variabel lokal dengan nama yang sama menutupinya. `collect_block_names` mencari nama yang harus disalin di seluruh pernyataan blok.
- Lambda bernama: `Closure` membawa `name`; saat dipanggil, nama itu diikat ke closure itu sendiri di scope perantara. Closure tidak menyimpan dirinya (tidak ada siklus `Rc`). Rekursi dibatasi kedalaman panggilan 1000 (`StackOverflow`). `show` mencetak `<lambda nama>` atau `<lambda>`.
- `for_each` memanggil fungsi untuk tiap elemen dari kiri ke kanan; `any` berhenti pada `true` pertama dan `all` pada `false` pertama (list kosong: `false` dan `true`); `flat_map` menyambung hasil dan dibatasi 10.000.000 elemen (`ListTooLong`); `zip_with` memanggil fungsi pada pasangan sejajar dan memberi `LengthMismatch` bila panjang berbeda, sebelum memanggil fungsi sekali pun. Error runtime dari fungsi menghentikan program.

### 5.8c-7. Struct, tuple, dan fungsi list baru (Tahap 23)

- `Value::Tuple(Rc<Vec<Value>>)` dan `Value::Struct(Rc<StructValue { name, fields: Vec<(String, Value)> }>)`. Keduanya bersemantik nilai: menyalin hanya menambah hitungan `Rc`, dan penyalinan sebenarnya terjadi saat salah satu berubah (`Rc::make_mut`).
- Interpreter menyimpan urutan field tiap struct dari definisinya (`structs`). Literal `Point(...)` menghitung nilai dalam urutan penulisan, lalu menyimpannya dalam urutan definisi, sehingga `Point(y: 2.0, x: 1.0)` sama dengan `Point(x: 1.0, y: 2.0)`.
- Jalur `set` dan tempat mutasi (`append(p.items, v)`) memakai `Step::{Index, Field}` dan `step_into`, yang menyalin struct, tuple, atau array bersama sebelum mengubah. Indeks di luar batas tetap `IndexOutOfBounds`; langkah yang tidak cocok dengan nilainya adalah galat internal (checker sudah menjamin ini tidak terjadi).
- `show` mencetak `Point(x: 1.0, y: 2.0)` dan `(1, "a")`; isi diberi format elemen (string dan char dikutip). Perbandingan `==` memakai kesamaan nilai; `collect_names` untuk closure mencakup tuple, field, literal struct, dan jalur `set`.
- `zip` galat `LengthMismatch` (kini membawa nama fungsi) bila panjang berbeda; `enumerate` menomori dari 0; `take`/`drop` memotong di panjang list (jumlah lebih besar tidak galat) dan jumlah negatif adalah `NegativeCount`. Semua mengembalikan `List` baru.

### 5.8d. Option dan Result

- Dua varian `Value`: `Option(Option<Box<Value>>)` dan `Result(Result<Box<Value>, String>)`. Semantik nilai; `==`/`!=` membandingkan isi.
- `show` dan `text`: `some(5)`, `none`, `ok(3)`, `fail("pesan")`. Isi memakai format elemen (string dan char diberi tanda kutip); `fail` menampilkan pesan dengan escape.
- `unwrap` pada `none` atau `fail` adalah `UnwrapFailed` (pesan `fail` ikut ditampilkan); `error_of` pada `ok` juga `UnwrapFailed`. `unwrap_or` mengevaluasi default lebih dulu (tidak malas).
- Fungsi `try_...` menjalankan fungsi biasanya dan mengubah galat yang dapat dipulihkan (`FileError`, `StringTooLong`, `ListTooLong`, `InvalidNumber`, `EndOfInput`) menjadi `none` atau `fail(<teks galat yang sama>)`. Galat lain, misalnya pembagian dengan nol di dalam argumen, tetap menghentikan program. `try_write_file`, `try_append_file`, dan `try_write_lines` menghasilkan `ok(true)`.
- `first` dan `last` membaca elemen; `pop` membuang elemen terakhir di tempat (`Scope::update`, tanpa menyalin bila tidak ada salinan lain) dan mengembalikannya sebagai Option.

### 5.8e. match

- Pola bersarang dicocokkan dari kiri ke kanan; pola struct mencari field menurut nama, pola tuple menurut posisi, dan nama mengikat salinan bagiannya. `let (a, b) be v`, `var ...`, dan `repeat for each (i, x) in ...` memakai pencocokan yang sama (selalu berhasil karena checker menolak pola yang bisa gagal); nama dideklarasikan di scope saat ini (atau scope iterasi).
- Nilai yang dicocokkan dievaluasi sekali. `case` diperiksa dari atas; yang pertama cocok dijalankan dalam scope baru berisi binding (nilai disalin, semantik nilai), lalu `match` selesai. `Flow` dari badan (`Return`, `Break`, `Continue`) diteruskan.
- Pemeriksa kelengkapan menjamin ada `case` yang cocok; bila tidak, interpreter melaporkan error internal.

### 5.8a. String

- `a + b` membentuk string baru; `text(x)` dan `{x}` dalam `f"..."` memakai format `show` (`2.0`, `true`, `[1, 2]`, string tanpa tanda kutip di tingkat atas).
- `length(s)` menghitung karakter Unicode, bukan byte: `length("héllo")` adalah 5.
- Hasil gabungan atau interpolasi dibatasi 16 MB (`MAX_STRING_BYTES`); lebih dari itu adalah `StringTooLong`, sehingga loop `set s to s + s` berhenti dengan error, bukan menghabiskan memori.

### 5.8b. Input dan file

- **`ask(prompt)`** menulis `prompt` ke output tanpa baris baru, mengosongkan buffer, lalu membaca satu baris dari input. `\n` atau `\r\n` di akhir dibuang (hanya satu). Baris terakhir tanpa line ending tetap dibaca. Input habis adalah `EndOfInput`; kegagalan baca (misalnya bukan UTF-8) adalah `InputFailed`. `meli run` memakai stdin; tanpa input (`run`/`run_source`), `ask` selalu `EndOfInput`.
- **`to_i32(s)`, `to_f32(s)`** membuang spasi di awal dan akhir lalu mem-parse. Teks yang bukan angka, di luar jangkauan, atau (untuk f32) bukan bilangan terhingga (`nan`, `inf`, `1e99`) adalah `InvalidNumber`; pesan memotong teks panjang menjadi 40 karakter.
- **`read_file`** membaca seluruh file sebagai UTF-8, paling banyak 16 MB (lebih dari itu `StringTooLong`). **`write_file`** menimpa atau membuat file; **`append_file`** menambah di akhir atau membuat file. **`file_exists`** benar juga untuk folder. Kegagalan I/O adalah `FileError { path, message }` dengan pesan dari sistem operasi.
- Path relatif terhadap direktori kerja `meli`; tidak ada sandbox. `meli check` tidak menjalankan apa pun.

### 5.9. Tensor

- Di runtime tensor adalah `Value::Array` bersarang yang berisi `F32`; shape sudah dijamin oleh type checker. Karena itu semantik nilai, indeks, `set t[i][j]`, `length`, iterasi, `==`/`!=`, dan format `show` sama dengan array: `[[1.0, 2.0], [3.0, 4.0]]`.
- `+ - * /` berjalan elementwise secara rekursif dengan aturan IEEE f32 (pembagian dengan nol menghasilkan `inf`/`NaN`, bukan error). Tensor dengan skalar memakai skalar itu untuk setiap elemen, dan urutan operand dipertahankan (`1.0 / v`). Unary `-` membalik setiap elemen.
- `@` menghitung `out[i][j] = sum_p a[i][p] * b[p][j]`; penjumlahan dilakukan berurutan menurut `p` mulai dari `0.0`, sehingga hasilnya deterministik. Operasi berantai (`a @ b @ c`) dihitung dari kiri.
- **Fungsi bawaan.** `zeros(d1, ...)` dan `ones(d1, ...)` membuat tensor baru setiap kali dipanggil. `transpose` menukar baris dan kolom matriks 2-D. `sum` menjumlahkan semua elemen berurutan menurut baris (row-major) mulai dari `0.0`, sehingga hasilnya deterministik. `relu(x)` adalah `0.0` bila `x < 0.0` dan `x` selain itu, jadi `NaN` tetap `NaN` dan `-0.0` tetap `-0.0`. `exp` memakai `f32::exp` dari pustaka standar Rust; `exp(1000.0)` adalah `inf` dan `exp(-1000.0)` adalah `0.0`. Hasil `exp` untuk argumen biasa dapat berbeda pada bit terakhir antar platform karena bergantung pada pustaka matematika sistem.
- Shape yang tidak cocok tidak pernah sampai ke interpreter; bila terjadi, itu adalah `Internal`. Satu-satunya error runtime khusus tensor adalah `IndexOutOfBounds` untuk indeks non-literal.
- Interpreter menelusuri AST secara langsung dan belum dioptimalkan; program dengan loop jutaan iterasi akan lambat.

## 6. Error runtime

`RuntimeError { kind, span }`, dengan `RuntimeErrorKind`: `IntegerOverflow`, `DivisionByZero`, `IndexOutOfBounds`, `StringTooLong`, `ListTooLong`, `EmptySeparator`, `UnwrapFailed`, `EndOfInput`, `InputFailed`, `InvalidNumber`, `FileError`, `StackOverflow`, `UninitializedName`, `OutputFailed`, `Internal`.

Span menunjuk ke ekspresi yang gagal (seluruh ekspresi biner untuk aritmetika, panggilan fungsi untuk `StackOverflow`).

## 7. API Rust

```rust
melilang::driver::compile(source: &str) -> Result<Program, Vec<Diagnostic>>   // memakai parse_recovering
melilang::driver::run_source(source: &str, output: &mut (dyn Write + Send)) -> Result<(), RunError>
melilang::interpreter::run(program: &Program, output: &mut (dyn Write + Send)) -> Result<(), RuntimeError>
melilang::driver::run_source_with_input(source: &str, input: &mut (dyn BufRead + Send), output: &mut (dyn Write + Send)) -> Result<(), RunError>
melilang::interpreter::run_with_input(program: &Program, input: &mut (dyn BufRead + Send), output: &mut (dyn Write + Send)) -> Result<(), RuntimeError>
melilang::diagnostic::render(file: &str, source: &str, diagnostic: &Diagnostic) -> String
melilang::cli::run_cli(args: &[String], out: &mut (dyn Write + Send), err: &mut dyn Write) -> i32
melilang::cli::run_cli_with_input(args: &[String], input: &mut (dyn BufRead + Send), out: &mut (dyn Write + Send), err: &mut dyn Write) -> i32   // `meli` memberi stdin
```

`RunError` adalah `Compile(Vec<Diagnostic>)` atau `Runtime(Diagnostic)`. Output `show` ditulis ke `output`, sehingga tes dapat menangkapnya tanpa memakai stdout.

## 8. Contoh program

`examples/`: `hello.mlg`, `factorial.mlg`, `fizzbuzz.mlg`, dan `training.mlg` (gradient descent sederhana). Semuanya diuji untuk lolos `check` dan menghasilkan output yang benar.