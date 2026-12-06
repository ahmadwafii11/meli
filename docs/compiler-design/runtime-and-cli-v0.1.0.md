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
- Setelah error compile, `meli` mencetak ringkasan `found N error(s) in <file>`. Error runtime tidak punya ringkasan.
- Lexer dan parser berhenti pada error pertama; semantic dan type checker melaporkan semua errornya.

## 4. Nilai runtime

| Nilai | Tipe MeliLang |
|---|---|
| `I32` | `i32` |
| `F32` | `f32` |
| `Bool` | `bool` |
| `String` | `String` |
| `Char` | `char` |
| `Range { start, end }` | hasil `a..b` |
| `Unit` | hasil fungsi tanpa `returns` |

### 4.1. Format `show`

| Nilai | Contoh output |
|---|---|
| `i32` | `42`, `-7` |
| `f32` | selalu dengan titik desimal: `1.0`, `0.001`, `0.33333334`, `10000000000.0`; nilai khusus `inf`, `-inf`, `NaN`, `-0.0` |
| `bool` | `true`, `false` |
| `String`, `char` | apa adanya, tanpa tanda kutip; escape sudah diterjemahkan (`\n` menjadi baris baru) |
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

### 5.6. Pemanggilan fungsi

- Kedalaman panggilan bersarang dibatasi **1000**. Panggilan ke-1001 yang bersarang adalah `StackOverflow`, dan pesannya menunjuk ke panggilan itu.
- Program berjalan di thread dengan stack 256 MB, sehingga batas 1000 tercapai jauh sebelum stack sebenarnya habis. Rekursi tak berujung menghasilkan error runtime, bukan crash.

### 5.7. Keterbatasan yang diketahui

- **Konstanta atau fungsi dipakai sebelum didefinisikan saat berjalan.** Fungsi dapat dipanggil sebelum definisinya, tetapi konstanta `define` baru ada setelah barisnya berjalan. Memanggil fungsi yang memakai konstanta sebelum baris `define` konstanta itu dieksekusi menghasilkan `UninitializedName`. Name resolution tidak mendeteksinya karena memeriksa teks, bukan urutan eksekusi.
- Array, tensor, dan `@` ditolak oleh type checker, sehingga tidak pernah sampai ke interpreter.
- Belum ada input (membaca dari pengguna), operasi file, atau fungsi bawaan selain `show`.
- Interpreter menelusuri AST secara langsung dan belum dioptimalkan; program dengan loop jutaan iterasi akan lambat.

## 6. Error runtime

`RuntimeError { kind, span }`, dengan `RuntimeErrorKind`: `IntegerOverflow`, `DivisionByZero`, `StackOverflow`, `UninitializedName`, `OutputFailed`, `Internal`.

Span menunjuk ke ekspresi yang gagal (seluruh ekspresi biner untuk aritmetika, panggilan fungsi untuk `StackOverflow`).

## 7. API Rust

```rust
melilang::driver::compile(source: &str) -> Result<Program, Vec<Diagnostic>>
melilang::driver::run_source(source: &str, output: &mut (dyn Write + Send)) -> Result<(), RunError>
melilang::interpreter::run(program: &Program, output: &mut (dyn Write + Send)) -> Result<(), RuntimeError>
melilang::diagnostic::render(file: &str, source: &str, diagnostic: &Diagnostic) -> String
melilang::cli::run_cli(args: &[String], out: &mut (dyn Write + Send), err: &mut dyn Write) -> i32
```

`RunError` adalah `Compile(Vec<Diagnostic>)` atau `Runtime(Diagnostic)`. Output `show` ditulis ke `output`, sehingga tes dapat menangkapnya tanpa memakai stdout.

## 8. Contoh program

`examples/`: `hello.mlg`, `factorial.mlg`, `fizzbuzz.mlg`, dan `training.mlg` (gradient descent sederhana). Semuanya diuji untuk lolos `check` dan menghasilkan output yang benar.