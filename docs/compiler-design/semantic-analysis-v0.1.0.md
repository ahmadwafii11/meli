# MeliLang — Semantic Analysis v0.1.0

**Status:** Draft
**Component:** Semantic Analyzer (Tahap 4) dan Type Checker (Tahap 5)
**Implementation Language:** Rust (`src/semantic/`)

---

## 1. Tujuan

Semantic analysis memeriksa arti program setelah Parser selesai. Parser hanya memeriksa bentuk; tahap ini memeriksa nama, mutability, dan penempatan `return`. Pemeriksaan tipe adalah Tahap 5 dan dijelaskan pada bagian 7.

```rust
melilang::semantic::analyze(program: &Program) -> Result<(), Vec<SemanticError>>
```

Berbeda dari Parser, analyzer tidak berhenti pada error pertama. Semua error dikumpulkan dan diurutkan menurut posisi di source.

## 2. Simbol

| Simbol | Dibuat oleh | Dapat di-`set` |
|---|---|---|
| Variabel mutable | `var x be ...` | Ya |
| Variabel immutable | `let x be ...`, parameter fungsi, variabel `repeat for each` | Tidak |
| Konstanta | `define NAME as ...` | Tidak |
| Fungsi | `define function f(...)` | Tidak |
| Modul | `use a.b` (mendeklarasikan `a`) | Tidak |

## 3. Scope

1. **Scope global** berisi deklarasi tingkat atas.
2. **Scope fungsi** berisi parameter dan seluruh isi tubuh fungsi. Parameter dan tubuh berbagi satu scope, sehingga tubuh tidak boleh mendeklarasikan ulang parameter.
3. **Scope blok** dibuat untuk setiap cabang `when`, `otherwise when`, `otherwise`, dan tubuh `repeat while`.
4. **Scope loop** dibuat untuk `repeat for each`. Variabel loop dan isi tubuh berbagi satu scope.

Aturan:

- Mendeklarasikan ulang nama di scope yang sama adalah error `AlreadyDeclared`, termasuk lintas jenis (`let x` lalu `var x`, atau variabel dan fungsi bernama sama).
- Mendeklarasikan nama yang sama di scope yang lebih dalam diperbolehkan (shadowing).
- Nilai sebuah deklarasi diperiksa **sebelum** namanya dideklarasikan. `let x be x` adalah error `UndefinedName` kecuali ada `x` di scope luar.
- Nama baru baru terlihat setelah barisnya. Mengacu ke nama sebelum deklarasinya adalah `UndefinedName`.
- Nama yang dideklarasikan dalam sebuah blok tidak terlihat di luar blok itu.

## 4. Fungsi

- Nama fungsi dideklarasikan di awal scope tempat ia didefinisikan (dua pass). Karena itu fungsi dapat dipanggil sebelum definisinya, dan fungsi dapat saling memanggil atau memanggil dirinya sendiri (rekursi).
- Tubuh fungsi hanya melihat **konstanta, fungsi, dan modul** dari scope di luarnya. Variabel `let` atau `var` dari luar fungsi tidak terlihat dan menghasilkan `OuterVariableInFunction`. Ini berlaku juga untuk fungsi bersarang terhadap variabel lokal fungsi pembungkusnya.
- Nama lokal boleh menimpa variabel global, karena nama lokal ditemukan lebih dulu.
- `return` di luar fungsi adalah `ReturnOutsideFunction`.
- Pemanggilan memeriksa jumlah argumen (`WrongArgumentCount`). Memanggil nama yang bukan fungsi adalah `NotCallable`. Memanggil nama yang tidak ada adalah `UndefinedName`.

## 5. Mutability

`set x to ...` hanya valid bila `x` dideklarasikan dengan `var`.

| Sasaran `set` | Error |
|---|---|
| `let`, parameter, variabel loop | `AssignToImmutable` |
| Konstanta | `AssignToConstant` |
| Fungsi atau modul | `AssignToNonVariable` |
| Nama tidak ada | `UndefinedName` |

## 6. Import

- `use ml.layers` hanya mencatat nama modul `ml` di scope saat ini. Isi modul tidak diperiksa, karena member access belum ada di v0.1.0.
- `use ml` yang diulang di scope yang sama tidak menjadi error.
- `use ml` ketika `ml` sudah dideklarasikan sebagai hal lain adalah `AlreadyDeclared`.
- Satu-satunya fungsi bawaan adalah `length(xs)`. Ia berada di scope prelude di luar scope global, sehingga program boleh menyembunyikannya dengan mendeklarasikan nama `length` sendiri. Memanggil fungsi lain yang tidak didefinisikan di program adalah `UndefinedName`.

## 7. Type Checker

```rust
melilang::semantic::check(program: &Program) -> Result<(), Vec<SemanticError>>        // nama, lalu tipe
melilang::semantic::check_types(program: &Program) -> Result<(), Vec<SemanticError>>  // hanya tipe
```

`check` menjalankan `analyze` lebih dulu. Type checking baru berjalan bila tidak ada error nama, karena tipe dari nama yang tidak ada tidak bermakna. `check_types` dapat dipakai sendiri; nama yang tidak ditemukan dilewati tanpa error.

### 7.1. Tipe

`i32`, `f32`, `bool`, `String`, dan `char`. Dua tipe internal: `Unit` (hasil fungsi tanpa `returns`, bukan nilai) dan `Range` (nilai `0..10`). Tipe `Error` dipakai setelah sebuah kesalahan dan cocok dengan tipe apa pun, sehingga satu kesalahan hanya dilaporkan sekali.

Nama tipe peka huruf besar-kecil. Nama lain adalah `UnknownType`. `Array[T, N]` adalah array satu dimensi dengan elemen bertipe `T` dan panjang `N` yang ditulis di tipe (`Array[i32, 3]`). `N` harus literal bulat antara 1 dan `i32::MAX`, dan `T` boleh array lagi (`Array[Array[i32, 3], 2]`). Jumlah argumen yang salah adalah `InvalidTypeArguments`, panjang di luar rentang adalah `InvalidArrayLength`. Tipe generic lain (`Tensor[...]` dan lainnya) adalah `UnsupportedType` sampai Tahap 8.

Kecocokan tipe array bersifat mendalam: elemen dan panjang harus sama. `Array[i32, 3]` tidak cocok dengan `Array[i32, 4]`.

### 7.1.1. Array

- Literal `[a, b, c]`: elemen pertama yang tipenya diketahui menentukan tipe elemen, elemen lain harus cocok. Panjang literal menjadi panjang tipe.
- Literal kosong `[]` adalah `EmptyArrayLiteral`. Elemen bertipe `Range` adalah `InvalidElementType`.
- `xs[i]`: `xs` harus array (`NotIndexable`) dan `i` harus `i32` (`IndexNotInteger`). Hasilnya bertipe elemen. Indeks literal di luar batas adalah `ConstantIndexOutOfBounds` saat kompilasi; indeks non-literal diperiksa saat berjalan.
- `set xs[i] to v`: hanya untuk `var`, dan `v` harus bertipe elemen. Indeks bersarang (`set m[0][1] to 5`) ditelusuri langkah demi langkah.
- `length(xs)` menerima array dengan panjang apa pun dan menghasilkan `i32` (`ExpectedArray` bila argumen bukan array).
- Array boleh menjadi parameter dan hasil fungsi dengan panjang tertulis di tipe.
- Array hanya bisa dibandingkan dengan `is equal to` dan `is not equal to`, elemen demi elemen. Urutan (`is less than` dan seterusnya) tidak berlaku untuk array.

### 7.2. Literal dan inferensi

- Literal bilangan bulat bertipe `i32`; di luar jangkauan `i32` adalah `IntegerLiteralOutOfRange`. `-2147483648` diterima sebagai kasus khusus.
- Literal desimal bertipe `f32`; di luar jangkauan `f32` adalah `FloatLiteralOutOfRange`.
- Deklarasi tanpa anotasi mengambil tipe nilainya. Dengan anotasi, tipe nilai harus sama persis (`TypeMismatch`).
- Parameter fungsi dan variabel `repeat for each` (selalu `i32`) memiliki tipe yang dapat diketahui; konstanta `define` mengambil tipe nilainya.

### 7.3. Operator

| Operator | Aturan | Hasil |
|---|---|---|
| `+ - * / %` | kedua sisi `i32` atau kedua sisi `f32` | tipe operand |
| `-` (unary) | `i32` atau `f32` | tipe operand |
| `not` | `bool` | `bool` |
| `and`, `or` | kedua sisi `bool` | `bool` |
| `is equal to`, `is not equal to` | kedua sisi bertipe sama: `i32`, `f32`, `bool`, `String`, `char`, atau array dari tipe-tipe itu | `bool` |
| `is greater than`, `is less than`, `is at least`, `is at most` | kedua sisi bertipe sama: `i32`, `f32`, `char` | `bool` |
| `..` | kedua sisi `i32` | `Range` |
| `@` | belum didukung (`UnsupportedFeature`) | - |

Tidak ada konversi implisit: `1 + 1.0` adalah error. `i32 / i32` menghasilkan `i32`. `String + String` belum didukung; penggabungan string menunggu keputusan desain.

Perbandingan dan operator logika selalu menghasilkan `bool` walau operandnya salah, sehingga kesalahan tidak menjalar ke kondisi `when`.

### 7.4. Pernyataan

- Kondisi `when`, `otherwise when`, dan `repeat while` harus `bool` (`ConditionNotBool`).
- `repeat for each x in e`: `e` harus `Range` (`x` bertipe `i32`) atau array (`x` bertipe elemen). Selain itu adalah `NotIterable`.
- `set x to v`: tipe `v` harus sama dengan tipe `x`.
- `show` menerima nilai bertipe apa pun, kecuali panggilan yang tidak mengembalikan apa-apa.

### 7.5. Fungsi

- Tipe parameter wajib. Fungsi tanpa `returns` mengembalikan `Unit`: `return` tanpa nilai boleh, `return nilai` adalah `ReturnValueInVoidFunction`. Dengan `returns T`, `return` harus membawa nilai bertipe `T` (`MissingReturnValue`, `ReturnTypeMismatch`).
- Spesifikasi lama menyebut tipe kembalian dapat disimpulkan bila `returns` dihilangkan. Itu belum dilakukan: untuk v0.1.0, tanpa `returns` berarti tidak mengembalikan nilai.
- Argumen diperiksa terhadap tipe parameter (`ArgumentTypeMismatch`, posisi dihitung dari 1). Jumlah argumen diperiksa oleh name resolution.
- Panggilan yang hasilnya `Unit` hanya boleh berdiri sebagai statement; di tempat lain adalah `VoidValue`.
- Nama fungsi atau modul yang dipakai sebagai nilai (`let g be f`) adalah `NotAValue`.
- Memanggil sesuatu yang bukan fungsi, termasuk hasil panggilan (`f(1)(2)`), adalah `ExpressionNotCallable`.

### 7.6. Belum didukung

Tensor (tipe `Tensor[...]` adalah `UnsupportedType`), perkalian matriks `@` (`UnsupportedFeature`), array kosong, penggabungan string, serta konversi tipe eksplisit. Tensor dan `@` dirancang di Tahap 8.

## 8. Di luar cakupan

- Nilai konstanta tidak diperiksa apakah merupakan ekspresi konstan (`define A as x` dengan `x` variabel masih diterima).
- Pemeriksaan bahwa semua jalur fungsi mengembalikan nilai belum ada.
- Peringatan (variabel tidak dipakai, kode tak terjangkau) belum ada.
- Hasil analisis (tipe tiap ekspresi) belum disimpan di AST; checker hanya melaporkan error.

## 9. Error

`SemanticError { kind, span }`, dengan `SemanticErrorKind`.

Name resolution: `UndefinedName`, `AlreadyDeclared`, `AssignToImmutable`, `AssignToConstant`, `AssignToNonVariable`, `ReturnOutsideFunction`, `OuterVariableInFunction`, `NotCallable`, `WrongArgumentCount`.

Tipe: `TypeMismatch`, `UnknownType`, `UnsupportedType`, `UnsupportedFeature`, `InvalidOperandType`, `MismatchedOperands`, `ConditionNotBool`, `NotIterable`, `RangeBoundNotInteger`, `ArgumentTypeMismatch`, `ReturnTypeMismatch`, `ReturnValueInVoidFunction`, `MissingReturnValue`, `VoidValue`, `NotAValue`, `ExpressionNotCallable`, `IntegerLiteralOutOfRange`, `FloatLiteralOutOfRange`.

Array: `InvalidTypeArguments`, `InvalidArrayLength`, `EmptyArrayLiteral`, `InvalidElementType`, `NotIndexable`, `IndexNotInteger`, `ConstantIndexOutOfBounds`, `ExpectedArray`.

Pesan berformat `<pesan> at line L, column C`. Bila `i32` dan `f32` tertukar, pesan menambahkan catatan bahwa tidak ada konversi implisit.