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

Analyzer tidak berhenti pada error pertama. Semua error dikumpulkan dan diurutkan menurut posisi di source. Analyzer hanya berjalan bila parsing tidak menghasilkan error.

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
- `break` dan `continue` di luar perulangan adalah `BreakOutsideLoop` dan `ContinueOutsideLoop`. Yang dihitung adalah perulangan yang melingkupi pernyataan itu di dalam fungsi yang sama: sebuah perulangan tidak menembus definisi fungsi di dalamnya, dan kondisi atau iterable sebuah perulangan tidak termasuk badannya.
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
- Fungsi bawaan adalah `length`, `text`, `zeros`, `ones`, `transpose`, `sum`, `relu`, `exp`, `ask`, `to_i32`, `to_f32`, `read_file`, `write_file`, `append_file`, `file_exists`, `append`, `split`, `join`, `lines`, `read_lines`, `write_lines`, `some`, `none`, `ok`, `fail`, `is_some`, `is_none`, `is_ok`, `is_fail`, `unwrap`, `unwrap_or`, `error_of`, `try_to_i32`, `try_to_f32`, `try_ask`, `try_read_file`, `try_read_lines`, `try_write_file`, `try_append_file`, `try_write_lines`, `first`, `last`, dan `pop` (lihat 7.1.3). Semuanya berada di scope prelude di luar scope global, sehingga program boleh menyembunyikannya dengan mendeklarasikan nama yang sama. Jumlah argumen diperiksa di sini (`WrongArgumentCount`), kecuali `zeros` dan `ones` yang menerima satu argumen atau lebih dan diperiksa oleh type checker. Memanggil fungsi lain yang tidak didefinisikan di program adalah `UndefinedName`.

## 7. Type Checker

```rust
melilang::semantic::check(program: &Program) -> Result<(), Vec<SemanticError>>        // nama, lalu tipe
melilang::semantic::check_types(program: &Program) -> Result<(), Vec<SemanticError>>  // hanya tipe
```

`check` menjalankan `analyze` lebih dulu. Type checking baru berjalan bila tidak ada error nama, karena tipe dari nama yang tidak ada tidak bermakna. `check_types` dapat dipakai sendiri; nama yang tidak ditemukan dilewati tanpa error.

### 7.1. Tipe

`i32`, `f32`, `bool`, `String`, dan `char`. Dua tipe internal: `Unit` (hasil fungsi tanpa `returns`, bukan nilai) dan `Range` (nilai `0..10`). Tipe `Error` dipakai setelah sebuah kesalahan dan cocok dengan tipe apa pun, sehingga satu kesalahan hanya dilaporkan sekali.

Nama tipe peka huruf besar-kecil. Nama lain adalah `UnknownType`. `Array[T, N]` adalah array satu dimensi dengan elemen bertipe `T` dan panjang `N` yang ditulis di tipe (`Array[i32, 3]`). `N` harus literal bulat antara 1 dan `i32::MAX`, dan `T` boleh array lagi (`Array[Array[i32, 3], 2]`). Jumlah argumen yang salah adalah `InvalidTypeArguments`, panjang di luar rentang adalah `InvalidArrayLength`. `Tensor[f32, d1, d2, ...]` dijelaskan di 7.1.2. `List[T]` dijelaskan di 7.1.1c. `Option[T]` dan `Result[T]` dijelaskan di 7.1.1d. Tipe generic lain adalah `UnsupportedType`.

Kecocokan tipe array bersifat mendalam: elemen dan panjang harus sama. `Array[i32, 3]` tidak cocok dengan `Array[i32, 4]`.

### 7.1.1. Array

- Literal `[a, b, c]`: elemen pertama yang tipenya diketahui menentukan tipe elemen, elemen lain harus cocok. Panjang literal menjadi panjang tipe.
- Literal kosong `[]` adalah `EmptyArrayLiteral`. Elemen bertipe `Range` adalah `InvalidElementType`.
- `xs[i]`: `xs` harus array (`NotIndexable`) dan `i` harus `i32` (`IndexNotInteger`). Hasilnya bertipe elemen. Indeks literal di luar batas adalah `ConstantIndexOutOfBounds` saat kompilasi; indeks non-literal diperiksa saat berjalan.
- `set xs[i] to v`: hanya untuk `var`, dan `v` harus bertipe elemen. Indeks bersarang (`set m[0][1] to 5`) ditelusuri langkah demi langkah.
- `length(xs)` menerima array dengan panjang apa pun, tensor, atau `String`, dan menghasilkan `i32` (`ExpectedArray` untuk tipe lain). Untuk `String` hasilnya jumlah karakter.
- Array boleh menjadi parameter dan hasil fungsi dengan panjang tertulis di tipe.
- Array hanya bisa dibandingkan dengan `is equal to` dan `is not equal to`, elemen demi elemen. Urutan (`is less than` dan seterusnya) tidak berlaku untuk array.

### 7.1.1a. String

- `String + String` menghasilkan `String`. Tidak ada konversi implisit: `"n = " + 5` dan `String + char` adalah `MismatchedOperands`; `-`, `*`, `/` pada string adalah `InvalidOperandType`.
- `text(x)` menerima `i32`, `f32`, `bool`, `char`, `String`, array, dan tensor, dan menghasilkan `String`. `Range` adalah `NotConvertibleToText`.
- `f"...{e}..."` bertipe `String`; setiap `e` diperiksa seperti ekspresi biasa dan harus punya bentuk teks (aturan sama dengan `text`).
- Urutan string (`is less than`, dst.) tidak berlaku.

### 7.1.1b. Input dan file

Semua argumennya `String`; tipe lain adalah `ArgumentTypeMismatch`. Jumlah argumen diperiksa name resolution.

| Fungsi | Argumen | Hasil |
|---|---|---|
| `ask(prompt)` | String | String |
| `to_i32(s)`, `to_f32(s)` | String | i32, f32 |
| `read_file(path)` | String | String |
| `write_file(path, text)`, `append_file(path, text)` | String, String | tidak ada (hanya sebagai pernyataan; sebagai nilai adalah `VoidValue`) |
| `file_exists(path)` | String | bool |

### 7.1.1c. List

- `List[T]` mengambil tepat satu tipe elemen (jumlah argumen lain adalah `InvalidTypeArguments`). Panjangnya tidak ada di tipe, jadi tidak ada pengecekan indeks konstan.
- `List[A]` cocok dengan `List[B]` bila `A` cocok dengan `B`. `List` dan `Array` adalah tipe berbeda dan tidak saling menggantikan.
- Literal `[...]` tetap `Array` kecuali tipe yang diharapkan adalah `List` (anotasi, `set`, `return`, argumen fungsi/bawaan, atau sisi lain dari `is equal to`/`is not equal to`). Dalam kasus itu setiap elemen diperiksa terhadap tipe elemen, bersarang. `[]` hanya sah dalam kasus itu; di tempat lain adalah `EmptyArrayLiteral`.
- `xs[i]`, `set xs[i] to v`, `repeat for each`, `length`, `==`/`!=`, dan `text` bekerja seperti pada array.
- `append(xs, v)`: pernyataan (hasilnya `nothing`). Argumen pertama harus nama variabel `var` (`AppendTargetNotVariable` untuk ekspresi lain, `AppendToImmutable` untuk `let`, parameter, variabel loop, dan konstanta), harus bertipe `List` (`ExpectedList`), dan `v` harus bertipe elemen (`ArgumentTypeMismatch`). Pemeriksaan `var` dilakukan name resolution, hanya bila `append` masih fungsi bawaan (program boleh menyembunyikannya).
- `split(String, String) -> List[String]`, `join(List[String], String) -> String`, `lines(String) -> List[String]`, `read_lines(String) -> List[String]`, `write_lines(String, List[String])` (tanpa hasil).

### 7.1.1c-2. Operasi list lain

- `remove_at(xs, i) -> T`, `try_remove_at(xs, i) -> Option[T]`, `insert_at(xs, i, v)` (tanpa hasil): `xs` harus `List` (`ExpectedKind`), `i` bertipe `i32` dan `v` bertipe elemen (`ArgumentTypeMismatch`).
- `contains(x, v) -> bool`, `index_of(xs, v) -> Option[i32]`: `x` adalah `List`, `Array` atau (hanya `contains`) `String` dengan `v` bertipe `String`. Tipe elemen harus dapat dibandingkan (`NotComparableElements`).
- `slice(x, a, b)`: `List[T]` atau `Array[T, N]` memberi `List[T]`, `String` memberi `String`; `a` dan `b` bertipe `i32`.
- Target yang diubah (`append`, `pop`, `remove_at`, `try_remove_at`, `insert_at`) adalah tempat: `xs` atau `xs[i][j]...` dengan akar variabel `var`. Bukan tempat (misalnya hasil panggilan) adalah `AppendTargetNotVariable`, `PopTargetNotVariable`, atau `MutationTargetNotVariable`; akar yang bukan `var` adalah `AppendToImmutable`, `PopFromImmutable`, atau `MutateImmutable`. Nama di dalam indeks ikut diperiksa name resolution.

### 7.1.1c-3. Urut, balik, gabung

- `sort(xs)`, `reverse(xs)`, `extend(xs, ys)`: pernyataan tanpa hasil; `xs` adalah tempat dengan akar `var` bertipe `List` (aturan target sama dengan 7.1.1c-2). `sort` menuntut elemen `i32`, `f32`, `String`, atau `char` (`NotSortableElements`); `reverse` menerima elemen apa pun.
- `sorted(x)` dan `reversed(x) -> List[T]` menerima `List` atau `Array` dan tidak mengubah argumennya; `sorted` menuntut elemen yang dapat diurut.
- `extend`: `ys` diperiksa terhadap `List[T]` (jadi literal `[...]` dan `[]` sah) atau berupa `Array[T, N]`; selain itu `ArgumentTypeMismatch`.
- Literal array yang tipe harapannya `Array[E, N]` dengan `E` berupa `List`, `Option`, `Result` (atau array dari itu) diperiksa per elemen terhadap `E`, sehingga `Array[List[i32], 2] be [[1], []]` sah. Panjang literal harus sama dengan `N`.

### 7.1.1c-4. Fungsi sebagai nilai (Tahap 20)

- `Type::Function(parameters, result)`, ditulis `Function[A, B -> R]`. Dua tipe fungsi cocok bila jumlah parameter sama, tiap parameter cocok, dan hasilnya cocok. Tipe fungsi tidak dapat dibandingkan (`InvalidOperandType` pada `is equal to`) dan tidak dapat diindeks.
- Nama fungsi yang didefinisikan program (bukan fungsi bawaan) adalah ekspresi bertipe fungsi; fungsi bawaan adalah `NotAValue`, fungsi tanpa `returns` bertipe `Function[... -> nothing]`. Variabel lokal atau parameter bernama sama menutupinya.
- Pemanggilan: name resolution menerima panggilan ke variabel (tipenya baru diketahui checker). Callee bertipe fungsi diperiksa seperti fungsi biasa (jumlah argumen `WrongArgumentCount`, tipe `ArgumentTypeMismatch`); tipe lain adalah `ExpressionNotCallable`. Callee boleh ekspresi (`fs[0](3)`, `pick()(7)`).
- `sort_by(xs, key)`, `sorted_by(x, key)`: `key` harus `Function[T -> K]` dengan `K` salah satu dari `i32`, `f32`, `String`, `char` (`InvalidKeyFunction`). `sort_with(xs, compare)`, `sorted_with(x, compare)`: `compare` harus `Function[T, T -> i32]` (`ArgumentTypeMismatch`). `sort_by`/`sort_with` memakai aturan target yang sama dengan `sort`.
- `sum(x)` menerima juga `List`/`Array` dari `i32` (hasil `i32`) atau `f32` (hasil `f32`). `min(x)`, `max(x) -> Option[T]` untuk elemen yang dapat diurut (`NotSortableElements`). `count(x, v) -> i32` (juga `count(String, String)`) dan `unique(x) -> List[T]` menuntut elemen yang dapat dibandingkan (`NotComparableElements`).

### 7.1.1c-5. Lambda dan fungsi tingkat tinggi (Tahap 21)

- Resolver: lambda membuka scope baru yang berisi parameternya (parameter kembar adalah `AlreadyDeclared`, dan parameter menutupi nama luar). Badannya melihat variabel di sekitar lambda; aturan "fungsi tidak melihat variabel luar" hanya berlaku untuk fungsi bernama. Memanggil sebuah variabel diterima resolver dan diperiksa checker (7.1.1c-4).
- Checker: `check_against(lambda, Function[P -> R])` mengisi parameter yang tidak ditulis dari `P` (hasil `R` bertipe `Error` berarti hasil apa pun boleh). Parameter tanpa tipe dan tanpa konteks adalah `LambdaParameterNeedsType`. Tipe lambda adalah `Function[tipe parameter -> tipe badan]`; badan berupa panggilan fungsi tanpa hasil memberi `nothing`. Ketidaksesuaian dengan tipe yang diharapkan dilaporkan oleh pemanggil (`TypeMismatch` atau `ArgumentTypeMismatch`).
- `nothing` hanya sah sebagai tipe hasil di dalam `Function[...]`; di tempat lain `UnknownType`. Memakai hasil panggilan bertipe `nothing` sebagai nilai tetap `VoidValue`.
- `map(x, f) -> List[U]` (`f: Function[T -> U]`, `InvalidMappingFunction`), `filter(x, p) -> List[T]` (`p: Function[T -> bool]`), `reduce(x, awal, f) -> A` (`A` = tipe `awal`, `f: Function[A, T -> A]`), `min_by(x, k)`, `max_by(x, k) -> Option[T]` (`k` seperti `sort_by`). `x` adalah `List` atau `Array`. `sort_by`, `sort_with`, dan seterusnya memberi konteks tipe kepada lambda dengan cara yang sama.

### 7.1.1c-6. Lambda berblok, lambda bernama, dan fungsi list baru (Tahap 22)

- Resolver: nama lambda dideklarasikan sebagai fungsi (dengan jumlah parameternya) di scope tersendiri di luar scope parameter, jadi parameter dapat menutupi nama itu dan nama tidak terlihat di luar lambda. Badan blok memakai `visit_statements` dengan `function_depth` dinaikkan (jadi `return` sah) dan `loop_depth` di-reset (`break`/`continue` hanya untuk perulangan di dalam lambda). Berbeda dari `define function`, badan lambda tetap melihat variabel di sekitarnya.
- Variabel dari luar lambda bersifat baca-saja: `set` (juga `set xs[i]`) dan fungsi pengubah (`append`, `pop`, `remove_at`, `insert_at`, `sort`, `reverse`, `extend`, `sort_by`, `sort_with`) pada variabel `var` yang dideklarasikan di luar lambda terdekat adalah `CannotChangeCapturedVariable`. Variabel luar yang bukan `var` tetap `AssignToImmutable`. Variabel yang dibuat di dalam lambda bebas diubah.
- Checker: hasil blok adalah tipe `returns` bila ada, kalau tidak hasil yang diminta konteks (`Error` atau `nothing` berarti tidak ada batasan), kalau tidak `nothing`. `return` diperiksa terhadap tipe itu, bukan terhadap fungsi pembungkus (`ReturnTypeMismatch`, `MissingReturnValue`, `ReturnValueInVoidFunction`). Nama lambda masuk sebagai `Function` dengan tipe parameter dan hasil yang sama, sehingga panggilan rekursif diperiksa seperti panggilan fungsi. Parameter tanpa tipe dan tanpa konteks tetap `LambdaParameterNeedsType`.
- `for_each(x, f) -> nothing` (`f: Function[T -> nothing]`, hanya pernyataan; memakai hasilnya adalah `VoidValue`), `any(x, p)` dan `all(x, p) -> bool` (`p: Function[T -> bool]`), `flat_map(x, f) -> List[U]` (`f: Function[T -> List[U]]`, hasil `Array` juga diterima; `InvalidFlatMapFunction`), `zip_with(a, b, f) -> List[R]` (`f: Function[A, B -> R]`; `InvalidZipFunction`). `x`, `a`, `b` adalah `List` atau `Array`. Pelanggaran tipe predikat atau `for_each` adalah `ArgumentTypeMismatch` pada posisi 2.

### 7.1.1d. Option dan Result

- `Option[T]` dan `Result[T]` mengambil tepat satu tipe (`InvalidTypeArguments` untuk yang lain, termasuk `Result[T, E]`). Pesan kegagalan `Result` selalu `String`. Keduanya cocok bila tipe isinya cocok, dan tidak saling menggantikan.
- `some(x)` bertipe `Option[T]` dan `ok(x)` bertipe `Result[T]`, `T` tipe `x`. Di tempat yang tipenya diharapkan, `x` diperiksa terhadap tipe isi (jadi `some([])` bisa). `none()` dan `fail(pesan)` tidak punya petunjuk; bila tipe yang diharapkan tidak diketahui adalah `NeedsKnownType`. Tempat yang memberi tipe sama dengan `[]`: anotasi, `set`, `return`, argumen fungsi, `unwrap_or` kedua, dan sisi lain dari `is equal to`/`is not equal to`. Setelah tipe yang salah (`Type::Error`) tidak ada error tambahan.
- `is_some`, `is_none` (Option) dan `is_ok`, `is_fail` (Result) menghasilkan `bool`; `error_of(Result)` menghasilkan `String`; `unwrap(x)` dan `unwrap_or(x, default)` menerima Option atau Result dan menghasilkan tipe isinya. Tipe lain adalah `ExpectedKind`.
- `try_to_i32`, `try_to_f32` (`Option[i32]`/`Option[f32]`), `try_ask` (`Option[String]`), `try_read_file` (`Result[String]`), `try_read_lines` (`Result[List[String]]`), `try_write_file`, `try_append_file`, `try_write_lines` (`Result[bool]`). Argumen sama dengan versi biasanya.
- `first(xs)`, `last(xs)` dan `pop(xs)` menerima `List[T]` dan menghasilkan `Option[T]` (`ExpectedKind` untuk tipe lain). `pop` mengubah `xs` seperti `append`: argumennya harus nama variabel `var` (`PopTargetNotVariable`, `PopFromImmutable`). `pop` boleh jadi pernyataan.
- Option dan Result dapat dibandingkan dengan `==`/`!=` bila tipe isinya dapat dibandingkan; tidak punya urutan, tidak bisa diindeks atau diiterasi. `show`/`text` dapat diterapkan.

### 7.1.1e. match

- Nilai yang dicocokkan harus `Option[T]`, `Result[T]`, tuple, atau struct (`NotMatchable` untuk tipe lain). Pola `some`/`none` hanya untuk Option, `ok`/`fail` hanya untuk Result (`PatternTypeMismatch`); pola tuple butuh tuple dengan jumlah bagian sama (`PatternArityMismatch`); pola struct butuh struct bernama sama (`StructPatternMismatch`), field harus ada (`UnknownField`) dan tidak berulang (`DuplicateFieldValue`); `_` dan nama cocok dengan apa saja. Pola bersarang diperiksa terhadap tipe bagiannya. Satu nama tidak boleh muncul dua kali dalam satu pola (`DuplicatePatternBinding`, di resolver); nama pola struct harus struct (`NotAStruct`).
- Binding bertipe isi untuk `some(x)`/`ok(x)` dan `String` untuk `fail(x)`. Binding tidak dapat diubah dan hanya dikenal di dalam `case`-nya; ia boleh menutupi nama luar. Nama binding berbagi scope dengan badan `case`, jadi `let` dengan nama yang sama di badan itu adalah `AlreadyDeclared`. `_` tidak mendeklarasikan apa pun.
- Kelengkapan dihitung dengan algoritma kegunaan (usefulness, gaya Maranget) atas pola bersarang: `case (some(a), c)` bersama `case (none, c)` sudah lengkap. Untuk tuple dan struct, pesan kekurangannya meminta `case _:`. `UnreachableCase` juga berlaku untuk `case` yang sudah tercakup seluruhnya oleh `case` sebelumnya. Kelengkapan tidak dinilai bila tipe nilai mengandung `Type::Error`.
- Penguraian (`let (a, b) be v`, `var ...`) dan pola di `repeat for each` harus selalu cocok (`RefutablePattern`); bindingnya `let` atau `var` biasa. Pada `repeat for each`, bindingnya hanya ada di badan loop.
- Kelengkapan: semua kemungkinan harus tercakup atau ditutup dengan `case _:` (`NonExhaustiveMatch`, pesannya menyebut `case` yang kurang). `case` yang diulang, `case` setelah `case _:`, dan `case _:` yang tidak punya sisa untuk dicakup adalah `UnreachableCase`. Bila tipe nilai tidak diketahui (`Type::Error`), kelengkapan tidak diperiksa.
- `return`, `break`, dan `continue` mengikuti aturan biasa di dalam `case`.

### 7.1.1f. Struct dan tuple (Tahap 23)

- Resolver: nama struct dideklarasikan (`SymbolKind::Struct`) bersama fungsi di awal scope, jadi struct boleh dipakai sebelum definisinya. Definisi di luar tingkat atas adalah `StructNotAtTopLevel`; nama kembar adalah `AlreadyDeclared`. `Point(x: 1)` pada nama yang bukan struct adalah `NotAStruct`, `Point(1, 2)` adalah `StructNeedsFieldNames`, dan nama struct sebagai nilai adalah `StructUsedAsValue`. Langkah indeks pada target `set` atau tempat mutasi tetap diperiksa; aturan "variabel tangkapan baca-saja" (7.1.1c-6) berlaku untuk akar jalur.
- Checker: tipe baru `Type::Tuple(Vec<Type>)` dan `Type::Struct(Rc<StructType>)`. Struct sama hanya bila namanya sama; tuple sama bila panjang dan tiap elemen cocok. Tipe field diselesaikan sekali di awal untuk semua struct (urutan bebas); struct yang memuat dirinya, langsung atau lewat struct atau `List` lain, adalah `RecursiveStruct`; field kembar adalah `DuplicateFieldDeclaration`.
- `Point(...)`: tiap nilai diperiksa terhadap tipe field (jadi `[]`, `none()` bisa) lalu `TypeMismatch`; `UnknownField`, `DuplicateFieldValue`, dan `MissingFields` (menyebut field yang kurang). Literal tuple diperiksa elemen demi elemen terhadap tuple yang diharapkan.
- `x.nama` pada struct memberi tipe field (`UnknownField`), pada tuple memberi tipe posisi (`TupleIndexOutOfRange`, juga untuk nama bukan angka), dan pada tipe lain `NoFields`. `set` mengikuti jalur campuran indeks dan field dengan aturan yang sama.
- `==`/`!=` boleh bila semua isi dapat dibandingkan (struct berisi nilai fungsi tidak); tidak ada urutan, jadi `sort`, `min`, `max` pada elemen tuple atau struct adalah `NotSortableElements`.
- `zip(a, b) -> List[(A, B)]`, `enumerate(x) -> List[(i32, T)]`, `take(x, n)` dan `drop(x, n) -> List[T]` (`n` harus `i32`, `ArgumentTypeMismatch` posisi 2). `a`, `b`, `x` adalah `List` atau `Array`.

### 7.1.2. Tensor

- `Tensor[f32, d1, ..., dn]`: `n >= 1`, elemen `f32` saja. Argumen pertama selain `f32`, tanpa dimensi, atau dimensi yang bukan integer adalah `InvalidTypeArguments`; dimensi 0 atau lebih dari `i32::MAX` adalah `InvalidTensorDimension`. Kecocokan tipe membandingkan seluruh shape; `Tensor` dan `Array` tidak pernah cocok satu sama lain.
- **Literal.** Literal array hanya menjadi tensor bila tipe yang diharapkan diketahui: anotasi `let`/`var`, tipe target `set`, tipe parameter pada panggilan, dan tipe `returns`. Literal diperiksa tingkat demi tingkat terhadap shape: jumlah elemen yang salah adalah `TensorLiteralLength` (setiap baris diperiksa), elemen daun harus `f32` (`TypeMismatch`), dan sebuah baris boleh berupa variabel bertipe tensor yang shape-nya sesuai.
- **Elementwise.** Dua tensor ber-shape berbeda adalah `TensorShapeMismatch`. Tensor dengan `i32` adalah `MismatchedOperands`. `%` tidak berlaku untuk tensor (`InvalidOperandType` atau `MismatchedOperands`).
- **`@`.** Kedua operand harus tensor 2-D dengan dimensi dalam sama; selain itu `MatrixMultiplyShape` bila keduanya tensor, atau `InvalidOperandType`/`MismatchedOperands` bila salah satunya bukan tensor.
- **Indeks.** `t[i]` bertipe tensor tanpa dimensi pertama, atau `f32` bila sisa dimensi habis. Indeks literal diperiksa terhadap dimensi tersebut (`ConstantIndexOutOfBounds`). Mengindeks `f32` adalah `NotIndexable`.
- `length(t)` memberi dimensi pertama sebagai `i32`; `repeat for each x in t` memberi `x` bertipe baris tersebut.
- Tensor dapat dibandingkan dengan `is equal to` / `is not equal to` tetapi tidak berurutan. Unary `-` berlaku untuk tensor.

### 7.1.3. Fungsi bawaan tensor

| Fungsi | Argumen | Hasil |
|---|---|---|
| `zeros(d1, ..., dn)`, `ones(d1, ..., dn)` | `n >= 1` literal bulat antara 1 dan `i32::MAX` | `Tensor[f32, d1, ..., dn]` |
| `transpose(t)` | tensor 2-D `(m, n)` | `Tensor[f32, n, m]` |
| `sum(t)` | tensor berapa pun dimensinya | `f32` |
| `relu(x)`, `exp(x)` | `f32` atau tensor | tipe yang sama dengan argumen |

- Dimensi `zeros` dan `ones` harus ditulis sebagai literal bulat (`zeros(2, 3)`), bukan variabel atau ekspresi, supaya shape diketahui sebelum program berjalan. Bila tidak, `InvalidTensorShapeArguments`; dimensi di luar rentang adalah `InvalidTensorDimension`.
- Tensor yang dibuat `zeros` atau `ones` paling banyak 1.048.576 elemen (`TensorTooLarge`). Batas ini hanya berlaku untuk tensor yang dialokasikan; tipe `Tensor[...]` yang besar tetap sah selama tidak dibuat.
- Argumen yang salah jenis adalah `ExpectedTensor` (pesan: `expected a 2-dimensional tensor, found Tensor[f32, 3]`). Setelah error itu hasilnya tetap bertipe sesuai fungsi (`sum` tetap `f32`), sehingga tidak ada error susulan.
- Bentuk `zeros()` tanpa dimensi yang mengambil shape dari anotasi tidak didukung: interpreter tidak membawa tipe, sehingga shape harus tertulis di argumen.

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
| `+ - * /` pada tensor | dua tensor ber-shape sama, atau tensor dan `f32` di salah satu sisi | tipe tensor |
| `@` | dua tensor 2-D `(m, k)` dan `(k, n)` | `Tensor[f32, m, n]` |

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

Array kosong, penggabungan string, konversi tipe eksplisit, serta dtype tensor selain `f32`, dimensi dinamis, dan broadcasting.

## 8. Di luar cakupan

- Nilai konstanta tidak diperiksa apakah merupakan ekspresi konstan (`define A as x` dengan `x` variabel masih diterima).
- Pemeriksaan bahwa semua jalur fungsi mengembalikan nilai belum ada.
- Peringatan (variabel tidak dipakai, kode tak terjangkau) belum ada.
- Hasil analisis (tipe tiap ekspresi) belum disimpan di AST; checker hanya melaporkan error.

## 9. Error

`SemanticError { kind, span }`, dengan `SemanticErrorKind`.

Name resolution: `UndefinedName`, `AlreadyDeclared`, `AssignToImmutable`, `AssignToConstant`, `AssignToNonVariable`, `ReturnOutsideFunction`, `BreakOutsideLoop`, `ContinueOutsideLoop`, `OuterVariableInFunction`, `NotCallable`, `WrongArgumentCount`.

Tipe: `TypeMismatch`, `UnknownType`, `UnsupportedType`, `UnsupportedFeature`, `InvalidOperandType`, `MismatchedOperands`, `ConditionNotBool`, `NotIterable`, `RangeBoundNotInteger`, `ArgumentTypeMismatch`, `ReturnTypeMismatch`, `ReturnValueInVoidFunction`, `MissingReturnValue`, `VoidValue`, `NotAValue`, `ExpressionNotCallable`, `IntegerLiteralOutOfRange`, `FloatLiteralOutOfRange`.

String: `NotConvertibleToText`.

List: `ExpectedList`, `AppendTargetNotVariable`, `AppendToImmutable`.

List (Tahap 18-20): `MutationTargetNotVariable`, `MutateImmutable`, `NotComparableElements`, `NotSortableElements`, `InvalidKeyFunction`; lambda (Tahap 21): `LambdaParameterNeedsType`, `InvalidMappingFunction`.

Option dan Result: `ExpectedKind`, `NeedsKnownType`, `PopTargetNotVariable`, `PopFromImmutable`.

Match dan pola: `NotMatchable`, `PatternTypeMismatch`, `PatternArityMismatch`, `StructPatternMismatch`, `DuplicatePatternBinding`, `RefutablePattern`, `NonExhaustiveMatch`, `UnreachableCase`.

Array: `InvalidTypeArguments`, `InvalidArrayLength`, `EmptyArrayLiteral`, `InvalidElementType`, `NotIndexable`, `IndexNotInteger`, `ConstantIndexOutOfBounds`, `ExpectedArray`.

Tensor: `InvalidTensorDimension`, `TensorLiteralLength`, `TensorShapeMismatch`, `MatrixMultiplyShape`, `InvalidTensorShapeArguments`, `TensorTooLarge`, `ExpectedTensor` (dan `InvalidTypeArguments`, `TypeMismatch`, `ConstantIndexOutOfBounds` yang dipakai bersama array).

Pesan berformat `<pesan> at line L, column C`. Bila `i32` dan `f32` tertukar, pesan menambahkan catatan bahwa tidak ada konversi implisit.