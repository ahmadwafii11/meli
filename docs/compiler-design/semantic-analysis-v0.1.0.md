# MeliLang — Semantic Analysis v0.1.0

**Status:** Draft
**Component:** Semantic Analyzer (Tahap 4) dan Type Checker (Tahap 5)
**Implementation Language:** Rust (`src/semantic/`)

---

## 1. Tujuan

Semantic analysis memeriksa arti program setelah Parser selesai. Parser hanya memeriksa bentuk; tahap ini memeriksa nama, mutability, dan penempatan `return`. Pemeriksaan tipe dikerjakan di Tahap 5 dan dijelaskan pada bagian 7.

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
- Karena tidak ada fungsi bawaan selain statement `show`, memanggil fungsi yang tidak didefinisikan di program adalah `UndefinedName`.

## 7. Keputusan untuk Type Checker (Tahap 5)

Keputusan berikut sudah ditetapkan dan akan diimplementasikan di Tahap 5:

1. Tipe awal: `i32`, `f32`, `bool`, `String`, dan `char`. Tipe generic (`Array`, `Tensor`, dan lainnya) ditolak dengan pesan yang jelas sampai sistem tipenya dirancang.
2. Literal bilangan bulat bertipe `i32`; literal desimal bertipe `f32`.
3. Tidak ada konversi implisit. `i32 + f32` adalah error.
4. `i32 / i32` menghasilkan `i32` (pembagian bilangan bulat). Contoh `calculate_accuracy` pada spesifikasi sudah diubah memakai parameter `f32`.
5. Operator perbandingan menghasilkan `bool`; kondisi `when` dan `repeat while` harus `bool`.

## 8. Di luar cakupan

- Nilai konstanta tidak diperiksa apakah merupakan ekspresi konstan (`define A as x` dengan `x` variabel masih diterima).
- Fungsi sebagai nilai (`let g be f`) belum ditolak di tahap ini; keputusannya ada di type checker.
- Pemeriksaan bahwa semua jalur fungsi mengembalikan nilai belum ada.
- Peringatan (variabel tidak dipakai, kode tak terjangkau) belum ada.

## 9. Error

`SemanticError { kind, span }`, dengan `SemanticErrorKind`: `UndefinedName`, `AlreadyDeclared`, `AssignToImmutable`, `AssignToConstant`, `AssignToNonVariable`, `ReturnOutsideFunction`, `OuterVariableInFunction`, `NotCallable`, `WrongArgumentCount`.

Pesan berformat `<pesan> at line L, column C`.