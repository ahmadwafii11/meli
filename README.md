# MeliLang

MeliLang adalah bahasa pemrograman baru dengan sintaks *controlled natural language*
(kata-kata biasa seperti `let`, `be`, `when`, `is greater than`) dan fokus pada
machine learning. Compiler dan interpreter-nya ditulis dengan Rust. File sumber
memakai ekstensi `.mlg`.

> Status: v0.1.0, dalam pengembangan. Program dijalankan oleh interpreter
> tree-walking. Belum ada input pengguna, operasi file, atau `stdlib`.

```text
show "Hello, MeliLang!"
```

## Memulai

Butuh Rust (edisi 2024, versi stable terbaru).

```bash
git clone <url-repo-ini>
cd meli
cargo build

# jalankan sebuah program
cargo run -- run examples/hello.mlg

# hanya periksa nama dan tipe, tanpa menjalankan
cargo run -- check examples/hello.mlg
```

Setelah `cargo build`, binary-nya ada di `target/debug/meli`.

| Perintah | Fungsi |
|---|---|
| `meli run <file.mlg>` | memeriksa lalu menjalankan program |
| `meli check <file.mlg>` | memeriksa tanpa menjalankan |
| `meli --help`, `meli --version` | bantuan dan versi |

Kode keluar: `0` berhasil, `1` error kompilasi atau file tidak terbaca,
`2` error saat berjalan, `64` salah pemakaian perintah.

## Sekilas bahasa

```text
# Variabel dan konstanta
let name be "Meli"
var count: i32 be 0
define LEARNING_RATE as 0.01

set count to count + 1
show count

# Fungsi
define function square(x: i32) returns i32:
    return x * x

show square(7)

# Alur kontrol
repeat for each i in 1..4:
    when i % 2 is equal to 0 and i is greater than 1:
        show "even"
    otherwise when i is equal to 1:
        show "one"
    otherwise:
        show "odd"

repeat while count is less than 3:
    set count to count + 1

# Array: satu dimensi, panjang menjadi bagian tipe
var xs: Array[i32, 3] be [3, 1, 2]
set xs[0] to 9
show xs
show length(xs)

# Tensor: bentuk (shape) diperiksa sebelum program berjalan
let a: Tensor[f32, 2, 2] be [[1.0, 2.0], [3.0, 4.0]]
let b: Tensor[f32, 2, 2] be [[0.0, 1.0], [1.0, 0.0]]
show a @ b
show a * 2.0 + b

# Fungsi bawaan ML
show zeros(1, 2)             # [[0.0, 0.0]]
show transpose(a)            # [[1.0, 3.0], [2.0, 4.0]]
show sum(a)                  # 10.0
show relu(a - 2.0)           # [[0.0, 0.0], [1.0, 2.0]]
show exp(0.0)                # 1.0
```

Poin utama:

- **Tipe:** `i32`, `f32`, `bool`, `String`, `char`, `Array[T, N]`, dan `Tensor[f32, d1, d2, ...]`.
  Tidak ada konversi implisit antara `i32` dan `f32` (`1 + 1.0` adalah error).
- **Variabel:** `let` tidak bisa diubah, `var` bisa diubah dengan `set`, `define` untuk konstanta.
- **Blok** dibentuk dengan titik dua dan indentasi (spasi atau tab, tidak boleh dicampur).
- **Array dan tensor** punya semantik nilai: `let b be a` menyalin. Indeks mulai dari 0 dan
  indeks di luar batas adalah error.
- **Fungsi bawaan:** `length`, `zeros(2, 3)` dan `ones(2, 3)` (dimensi harus literal bulat agar shape diketahui sebelum program berjalan), `transpose`, `sum`, `relu`, dan `exp`. Program boleh menyembunyikan nama-nama ini dengan mendefinisikan fungsinya sendiri.
- **Tensor** mendukung `+ - * /` elementwise (dengan tensor lain ber-shape sama atau dengan `f32`)
  dan `@` untuk perkalian matriks. `a @ a` pada tensor 2x3 ditolak saat kompilasi.
- **Error** ditampilkan dengan kutipan baris dan penanda posisi, dan semua error sintaks
  dilaporkan sekaligus (maksimal 20):

```text
error: expected f32, found i32 (there is no implicit conversion between i32 and f32)
 --> main.mlg:3:15
  |
3 | let x: f32 be 1
  |               ^

found 1 error in main.mlg
```

Perbandingan sintaks dengan Python, JavaScript, Rust, dan Go ada di bagian [MeliLang dibandingkan bahasa lain](#melilang-dibandingkan-bahasa-lain).

Contoh lengkap ada di folder [`examples/`](examples): `hello`, `factorial`, `fizzbuzz`,
`arrays` (bubble sort), `tensors` (satu lapisan linear), `ml_builtins` (forward pass dengan `relu`, `exp`, `sum`), `strings` (gabung string dan interpolasi), `input` (`ask` dan angka dari pengguna), `files` (baca dan tulis file), `lists` (`List`, `append`, `split`), `options` (`Option`, `Result`, `try_...`), dan `training` (gradient descent).

## MeliLang dibandingkan bahasa lain

Bagian ini menunjukkan cara menulis hal-hal dasar di MeliLang, berdampingan dengan
Python, JavaScript, Rust, dan Go. Semua kode MeliLang di bawah sudah dijalankan dengan `meli`.
Di MeliLang satu baris adalah satu pernyataan, tidak ada titik koma, dan blok dibuka dengan
titik dua lalu indentasi.

### Hello World

**MeliLang**
```text
show "Hello, World!"
```

**Python**
```python
print("Hello, World!")
```

**JavaScript**
```javascript
console.log("Hello, World!");
```

**Rust**
```rust
fn main() {
    println!("Hello, World!");
}
```

**Go**
```go
package main

import "fmt"

func main() {
    fmt.Println("Hello, World!")
}
```

MeliLang tidak butuh fungsi `main`. Pernyataan tingkat atas berjalan dari atas ke bawah,
seperti skrip Python. `show` adalah pernyataan, bukan fungsi. Tulis `show x`; `show(x)` kebetulan juga jalan, tetapi tanda kurungnya hanya pengelompokan ekspresi.

### Variabel dan konstanta

**MeliLang**
```text
let name be "Meli"       # tidak bisa diubah
var score be 0           # bisa diubah
set score to score + 10  # mengubah var memakai `set`
define PI as 3.14159     # konstanta
let age: i32 be 20       # dengan tipe tertulis
```

**Python**
```python
name = "Meli"
score = 0
score = score + 10
PI = 3.14159        # konstanta hanya berupa kesepakatan penamaan
age: int = 20
```

**JavaScript**
```javascript
const name = "Meli";
let score = 0;
score = score + 10;
const PI = 3.14159;
```

**Rust**
```rust
let name = "Meli";
let mut score = 0;
score = score + 10;
const PI: f64 = 3.14159;
let age: i32 = 20;
```

**Go**
```go
name := "Meli"
score := 0
score = score + 10
const PI = 3.14159
var age int32 = 20
```

Perbedaan utama: mengubah nilai selalu memakai kata `set`, sedangkan `=` tidak dipakai sama sekali.
Seperti Rust, variabel tidak bisa diubah kecuali dideklarasikan dengan `var`. Mencoba `set` pada
`let` adalah error saat kompilasi.

### Aritmetika

**MeliLang**
```text
let a be 10
let b be 3
show a + b        # 13
show a - b        # 7
show a * b        # 30
show a / b        # 3     (i32 dibagi i32 menghasilkan i32)
show a % b        # 1
show 10.0 / 4.0  # 2.5
show -a           # -10
```

**Python**
```python
a = 10
b = 3
print(a + b)       # 13
print(a / b)       # 3.3333333333333335  (/ selalu menghasilkan float)
print(a // b)      # 3
print(a % b)       # 1
print(10.0 / 4.0)  # 2.5
```

**JavaScript**
```javascript
const a = 10, b = 3;
console.log(a + b);              // 13
console.log(a / b);              // 3.3333333333333335
console.log(Math.floor(a / b));  // 3
console.log(a % b);              // 1
```

**Rust**
```rust
let (a, b) = (10, 3);
println!("{}", a / b);        // 3   (pembagian bilangan bulat)
println!("{}", a % b);        // 1
println!("{}", 10.0 / 4.0);   // 2.5
```

**Go**
```go
a, b := 10, 3
fmt.Println(a / b)         // 3
fmt.Println(a % b)         // 1
fmt.Println(10.0 / 4.0)    // 2.5
```

Perilaku aritmetika MeliLang mengikuti Rust dan Go, bukan Python atau JavaScript:

- `i32 / i32` menghasilkan `i32` (dibulatkan ke nol), bukan `f32`.
- `i32` dan `f32` tidak pernah dicampur otomatis. `1 + 1.0` adalah error saat kompilasi; tulis `1.0 + 1.0`.
- Overflow `i32` dan pembagian bilangan bulat dengan nol adalah error saat berjalan, bukan hasil yang membungkus atau `inf`.
  Pada `f32`, hasilnya mengikuti IEEE (`1.0 / 0.0` adalah `inf`).

### Perbandingan dan logika

MeliLang memakai kata, bukan simbol. Menulis `x > 1` adalah error (`unexpected character '>'`).

**MeliLang**
```text
let x be 7
show x is greater than 5 and x is less than 10   # true
show not (x is equal to 7)                       # false
show x is not equal to 3                         # true
show x is at least 7                             # true  (>=)
show x is at most 6                              # false (<=)
```

| Arti | MeliLang | Python | JavaScript | Rust | Go |
|---|---|---|---|---|---|
| sama dengan | `is equal to` | `==` | `===` | `==` | `==` |
| tidak sama | `is not equal to` | `!=` | `!==` | `!=` | `!=` |
| lebih besar | `is greater than` | `>` | `>` | `>` | `>` |
| lebih kecil | `is less than` | `<` | `<` | `<` | `<` |
| lebih besar atau sama | `is at least` | `>=` | `>=` | `>=` | `>=` |
| lebih kecil atau sama | `is at most` | `<=` | `<=` | `<=` | `<=` |
| dan, atau, bukan | `and`, `or`, `not` | `and`, `or`, `not` | `&&`, `\|\|`, `!` | `&&`, `\|\|`, `!` | `&&`, `\|\|`, `!` |

Perbandingan tidak boleh dirantai: `1 is less than x is less than 10` adalah error, berbeda
dengan Python (`1 < x < 10`). Tulis dua perbandingan dan hubungkan dengan `and`.

### Kondisi (if-else-elif)

**MeliLang**
```text
let x be 7

when x is greater than 10:
    show "big"
otherwise when x is greater than 5:
    show "medium"
otherwise:
    show "small"
```

**Python**
```python
if x > 10:
    print("big")
elif x > 5:
    print("medium")
else:
    print("small")
```

**JavaScript**
```javascript
if (x > 10) {
  console.log("big");
} else if (x > 5) {
  console.log("medium");
} else {
  console.log("small");
}
```

**Rust**
```rust
if x > 10 {
    println!("big");
} else if x > 5 {
    println!("medium");
} else {
    println!("small");
}
```

**Go**
```go
if x > 10 {
    fmt.Println("big")
} else if x > 5 {
    fmt.Println("medium")
} else {
    fmt.Println("small")
}
```

`when` setara `if`, `otherwise when` setara `else if`, dan `otherwise` setara `else`.
Kondisinya harus bertipe `bool`; angka tidak bisa dipakai sebagai kondisi (`when 1:` adalah error).

### Perulangan `for`

**MeliLang**
```text
repeat for each i in 0..3:
    show i               # 0, 1, 2

let fruits: Array[String, 3] be ["apple", "banana", "cherry"]
repeat for each fruit in fruits:
    show fruit
```

**Python**
```python
for i in range(3):
    print(i)

for fruit in ["apple", "banana", "cherry"]:
    print(fruit)
```

**JavaScript**
```javascript
for (let i = 0; i < 3; i++) {
  console.log(i);
}

for (const fruit of ["apple", "banana", "cherry"]) {
  console.log(fruit);
}
```

**Rust**
```rust
for i in 0..3 {
    println!("{}", i);
}

for fruit in ["apple", "banana", "cherry"] {
    println!("{}", fruit);
}
```

**Go**
```go
for i := 0; i < 3; i++ {
    fmt.Println(i)
}

for _, fruit := range []string{"apple", "banana", "cherry"} {
    fmt.Println(fruit)
}
```

Rentang `a..b` sudah mencakup `a` dan tidak mencakup `b`, sama seperti `0..3` di Rust dan
`range(0, 3)` di Python. Tidak ada `for` gaya C dengan tiga bagian.

### Perulangan `while`

**MeliLang**
```text
var n be 3
repeat while n is greater than 0:
    show n               # 3, 2, 1
    set n to n - 1
```

**Python**
```python
n = 3
while n > 0:
    print(n)
    n = n - 1
```

**JavaScript**
```javascript
let n = 3;
while (n > 0) {
  console.log(n);
  n = n - 1;
}
```

**Rust**
```rust
let mut n = 3;
while n > 0 {
    println!("{}", n);
    n = n - 1;
}
```

**Go**
```go
n := 3
for n > 0 {
    fmt.Println(n)
    n = n - 1
}
```

**`while true`, `break`, dan `continue`.** Namanya sama dengan di Python, JavaScript, Rust, dan Go.
`break` keluar dari perulangan terdalam, `continue` lanjut ke putaran berikutnya:

**MeliLang**
```text
var tries be 0

repeat while true:
    set tries to tries + 1
    when tries is equal to 3:
        break

show tries               # 3

repeat for each i in 0..6:
    when i % 2 is equal to 0:
        continue
    show i               # 1, 3, 5
```

**Python**
```python
tries = 0
while True:
    tries += 1
    if tries == 3:
        break
```

Keduanya hanya berlaku untuk perulangan terdalam dan tidak punya label. Di luar perulangan, keduanya adalah error saat kompilasi. Di dalam fungsi, `return` juga menghentikan perulangan.

### Fungsi

**MeliLang**
```text
define function add(a: i32, b: i32) returns i32:
    return a + b

define function greet(who: String):
    show who

show add(2, 3)           # 5
greet("Meli")            # Meli
```

**Python**
```python
def add(a: int, b: int) -> int:
    return a + b

def greet(who: str):
    print(who)
```

**JavaScript**
```javascript
function add(a, b) {
  return a + b;
}

function greet(who) {
  console.log(who);
}
```

**Rust**
```rust
fn add(a: i32, b: i32) -> i32 {
    a + b
}

fn greet(who: &str) {
    println!("{}", who);
}
```

**Go**
```go
func add(a, b int32) int32 {
    return a + b
}

func greet(who string) {
    fmt.Println(who)
}
```

- Tipe parameter wajib ditulis, seperti Rust dan Go. Tipe hasil ditulis setelah `returns`;
  tanpa `returns`, fungsi tidak mengembalikan nilai.
- Fungsi bisa dipanggil sebelum definisinya di file yang sama.
- Fungsi hanya melihat konstanta (`define`), fungsi lain, dan modul dari luar. Variabel `let`
  atau `var` dari luar tidak terlihat di dalam fungsi, berbeda dengan Python dan JavaScript.
  Kirim nilainya sebagai argumen.
- Rekursi dibatasi 1000 panggilan bersarang, lalu menjadi error yang jelas, bukan crash.

### Array

**MeliLang**
```text
var nums: Array[i32, 3] be [1, 2, 3]
set nums[0] to 10
show nums[0]             # 10
show length(nums)        # 3
show nums                # [10, 2, 3]

var copy be nums         # menyalin seluruh array
set copy[1] to 99
show nums                # [10, 2, 3]  (tidak berubah)
```

**Python**
```python
nums = [1, 2, 3]
nums[0] = 10
print(len(nums))
copy = nums              # BUKAN salinan: keduanya menunjuk list yang sama
copy[1] = 99
print(nums)              # [10, 99, 3]
```

**JavaScript**
```javascript
let nums = [1, 2, 3];
nums[0] = 10;
console.log(nums.length);
let copy = nums;         // juga bukan salinan
```

**Rust**
```rust
let mut nums: [i32; 3] = [1, 2, 3];
nums[0] = 10;
println!("{}", nums.len());
let mut copy = nums;     // array disalin
copy[1] = 99;
```

**Go**
```go
nums := [3]int32{1, 2, 3}
nums[0] = 10
fmt.Println(len(nums))
copy := nums             // array disalin
```

`Array[T, N]` paling mirip array `[T; N]` di Rust atau `[N]T` di Go: panjangnya tetap dan menjadi
bagian dari tipe, jadi `Array[i32, 3]` dan `Array[i32, 4]` adalah tipe yang berbeda. Berbeda dari
list Python dan array JavaScript, tidak ada `append`, dan menyalin (`let b be a`, atau mengirim ke
fungsi) tidak pernah berbagi data. Indeks mulai dari 0 dan di luar batas adalah error
(saat kompilasi bila indeksnya angka tertulis, selain itu saat berjalan).

### String

Menggabungkan dua `String` memakai `+`. MeliLang tidak mengubah tipe diam-diam, jadi
`"n = " + 5` adalah error; pakai `text(5)` atau interpolasi `f"..."`. Isi `{...}` boleh
ekspresi apa saja, kecuali yang memuat tanda kutip atau kurung kurawal. Tulis `{{` dan `}}`
untuk kurung kurawal biasa. Hasil gabungan dibatasi 16 MB.

**MeliLang**
```text
let name be "Meli"
let score be 41

show "Hello, " + name + "!"            # Hello, Meli!
show f"{name}: {score + 1}"            # Meli: 42
show "score = " + text(score)          # score = 41
show length("héllo")                   # 5
```

**Python**
```python
name = "Meli"
score = 41
print("Hello, " + name + "!")
print(f"{name}: {score + 1}")
print("score = " + str(score))
print(len("héllo"))
```

**JavaScript**
```javascript
const name = "Meli";
const score = 41;
console.log("Hello, " + name + "!");
console.log(`${name}: ${score + 1}`);
console.log("score = " + score);   // angka diubah otomatis
```

**Rust**
```rust
let name = "Meli";
let score = 41;
println!("Hello, {}!", name);
println!("{}: {}", name, score + 1);
println!("{}", "héllo".chars().count());
```

**Go**
```go
name := "Meli"
score := 41
fmt.Println("Hello, " + name + "!")
fmt.Printf("%s: %d\n", name, score+1)
fmt.Println(utf8.RuneCountInString("héllo"))
```

### List

`List[T]` adalah daftar yang panjangnya berubah (tipe `Array[T, N]` panjangnya tetap). `[]` hanya
sah bila tipenya sudah diketahui, misalnya dari anotasi. `append(xs, v)` menambah di akhir dan
dipakai sebagai pernyataan: `xs` harus nama variabel `var`. `split`, `join`, `lines`, dan
`read_lines` mengubah teks dari dan ke list. List berperilaku sebagai nilai: `let b be a`
menyalin (copy-on-write). Satu list dibatasi 10 juta elemen.

Operasi lain: `remove_at(xs, i)` menghapus elemen ke-`i` dan mengembalikannya (`try_remove_at`
mengembalikan `Option` bila indeks di luar batas), `insert_at(xs, i, v)` menyisipkan sebelum
elemen ke-`i` (`i` boleh sama dengan `length(xs)`), `contains(xs, v)` dan `index_of(xs, v)`
(`Option[i32]`, kemunculan pertama) mencari, dan `slice(xs, mulai, akhir)` menyalin bagian
`mulai` sampai sebelum `akhir`. `contains` dan `slice` juga bekerja pada `String` (per karakter),
dan semuanya yang hanya membaca juga menerima `Array`. Indeks di luar batas atau batas `slice`
yang salah menghentikan program. Yang mengubah list (`append`, `pop`, `remove_at`, `insert_at`)
menerima variabel `var` atau elemennya, misalnya `append(rows[0], 5)` pada `List[List[i32]]`.

Urut dan gabung: `sort(xs)` mengurutkan menaik di tempat (elemen `i32`, `f32`, `String`, atau
`char`; `String` menurut titik kode Unicode, `NaN` di akhir) dan `reverse(xs)` membalik; untuk
menurun pakai keduanya. `sorted(x)` dan `reversed(x)` mengembalikan `List` baru tanpa mengubah
aslinya (`x` boleh `Array`). `extend(xs, ys)` menambahkan semua elemen `ys` (`List` atau `Array`)
ke `xs`. Sebuah `Array` boleh berisi list, misalnya `Array[List[i32], 2]`: panjang array tetap,
tetapi tiap list di dalamnya bisa dilebarkan dengan `append(a[0], 1)`.

```text
var xs: List[String] be ["a", "b", "c"]

show remove_at(xs, 1)            # b
insert_at(xs, 0, "z")
show xs                          # ["z", "a", "c"]
show contains(xs, "c")           # true
show index_of(xs, "q")           # none
show slice(xs, 1, 3)             # ["a", "c"]
show slice("hello world", 6, 11) # world

var rows: List[List[i32]] be [[1], [2]]
append(rows[0], 7)
show rows                        # [[1, 7], [2]]

var scores: List[i32] be [72, 90, 85]
sort(scores)
reverse(scores)
show scores                      # [90, 85, 72]
extend(scores, [60])
show sorted(scores)              # [60, 72, 85, 90]
```

**MeliLang**
```text
var xs: List[i32] be []
append(xs, 1)
append(xs, 2)

let words be split("a,b,c", ",")
show xs                          # [1, 2]
show join(words, "-")            # a-b-c
show lines("one\ntwo\n")        # ["one", "two"]
```

**Python**
```python
xs = []
xs.append(1)
xs.append(2)

words = "a,b,c".split(",")
print(xs)
print("-".join(words))
print("one\ntwo\n".splitlines())
```

**JavaScript**
```javascript
const xs = [];
xs.push(1);
xs.push(2);

const words = "a,b,c".split(",");
console.log(xs);
console.log(words.join("-"));
console.log("one\ntwo\n".split("\n").filter(Boolean));
```

**Rust**
```rust
let mut xs: Vec<i32> = Vec::new();
xs.push(1);
xs.push(2);

let words: Vec<&str> = "a,b,c".split(',').collect();
println!("{:?}", xs);
println!("{}", words.join("-"));
println!("{:?}", "one\ntwo\n".lines().collect::<Vec<_>>());
```

**Go**
```go
xs := []int{}
xs = append(xs, 1)
xs = append(xs, 2)

words := strings.Split("a,b,c", ",")
fmt.Println(xs)
fmt.Println(strings.Join(words, "-"))
```

### Option dan Result

`Option[T]` berarti "ada nilai bertipe `T`, atau tidak ada". `Result[T]` berarti "berhasil membawa
`T`, atau gagal membawa pesan `String`". Dibuat dengan `some(x)`, `none()`, `ok(x)`, dan
`fail("pesan")`. `none()` dan `fail(...)` tidak punya nilai untuk dijadikan petunjuk tipe, jadi
tipenya harus diketahui dari anotasi, `set`, `return`, atau argumen fungsi. Isinya dibaca dengan
`is_some`, `is_none`, `is_ok`, `is_fail`, `unwrap` (error runtime bila kosong atau gagal),
`unwrap_or`, dan `error_of`. Fungsi `try_to_i32`, `try_to_f32`, `try_ask`, `try_read_file`,
`try_read_lines`, `try_write_file`, `try_append_file`, dan `try_write_lines` melaporkan kegagalan
sebagai nilai, bukan menghentikan program. Dengan `first(xs)`, `last(xs)`, dan `pop(xs)`
list kosong juga tidak menyebabkan error.

**MeliLang**
```text
let age: Option[i32] be try_to_i32("42")
let bad: Option[i32] be try_to_i32("abc")

show age                         # some(42)
show bad                         # none
show unwrap_or(bad, 0)           # 0

let file: Result[String] be try_read_file("missing.txt")
when is_fail(file):
    show error_of(file)
```

**Python**
```python
def try_int(s):
    try:
        return int(s)
    except ValueError:
        return None

age = try_int("42")
bad = try_int("abc")
print(age)
print(bad if bad is not None else 0)

try:
    open("missing.txt").read()
except OSError as e:
    print(e)
```

**JavaScript**
```javascript
const age = Number.parseInt("42", 10);
const bad = Number.parseInt("abc", 10);   // NaN, bukan null
console.log(age);
console.log(Number.isNaN(bad) ? 0 : bad);

try {
  require("fs").readFileSync("missing.txt", "utf8");
} catch (e) {
  console.log(e.message);
}
```

**Rust**
```rust
let age: Option<i32> = "42".parse().ok();
let bad: Option<i32> = "abc".parse().ok();
println!("{:?}", age);
println!("{}", bad.unwrap_or(0));

let file: Result<String, _> = std::fs::read_to_string("missing.txt");
if let Err(e) = &file {
    println!("{}", e);
}
```

**Go**
```go
age, err := strconv.Atoi("42")
fmt.Println(age, err)
bad, err := strconv.Atoi("abc")
if err != nil {
    bad = 0
}
fmt.Println(bad)

_, err = os.ReadFile("missing.txt")
if err != nil {
    fmt.Println(err)
}
```

### Fungsi sebagai nilai dan urut dengan fungsi

Nama fungsi yang sudah didefinisikan boleh dipakai sebagai nilai: disimpan di variabel,
dikirim sebagai argumen, dikembalikan, atau ditaruh di list. Tipenya `Function[A, B -> R]`
(parameter, lalu `->`, lalu hasil), dan memanggilnya sama dengan memanggil fungsi biasa. Fungsi
tanpa `returns` juga bisa, dengan tipe hasil `nothing`: `Function[i32 -> nothing]`. Fungsi tidak
bisa dibandingkan dengan `is equal to`; `show` mencetak `<function nama>`. Fungsi bernama
MeliLang tidak melihat variabel di luarnya.

Dengan itu, `sort_by(xs, kunci)` mengurutkan menurut kunci (fungsi satu elemen yang
mengembalikan `i32`, `f32`, `String`, atau `char`) dan `sort_with(xs, banding)` memakai fungsi
dua elemen yang mengembalikan `i32` (negatif: kiri dulu, nol: sama, positif: kanan dulu).
Keduanya stabil dan menerima elemen tipe apa pun; `sorted_by` dan `sorted_with` mengembalikan
list baru. Untuk ringkasan list: `sum(x)` (`i32` atau `f32`; list kosong adalah error runtime
karena tipenya tidak diketahui saat berjalan), `min(x)` dan `max(x)` (`Option`, `none` bila
kosong), `count(x, v)` (juga `count(teks, bagian)`), dan `unique(x)` (kemunculan pertama saja,
urutan dipertahankan).

**MeliLang**
```text
define function length_of(word: String) returns i32:
    return length(word)

define function longest_first(a: String, b: String) returns i32:
    return length(b) - length(a)

define function apply(f: Function[i32 -> i32], x: i32) returns i32:
    return f(x)

var words: List[String] be ["pear", "fig", "banana"]

sort_by(words, length_of)
show words                       # ["fig", "pear", "banana"]
sort_with(words, longest_first)
show words                       # ["banana", "pear", "fig"]
show sum([1, 2, 3])              # 6
show max([4, 9, 2])              # some(9)
show unique([3, 1, 3])           # [3, 1]
```

**Python**
```python
words.sort(key=len)
words.sort(key=functools.cmp_to_key(lambda a, b: len(b) - len(a)))
sum([1, 2, 3]); max([4, 9, 2]); list(dict.fromkeys([3, 1, 3]))
```

**JavaScript**
```javascript
words.sort((a, b) => a.length - b.length);
[1, 2, 3].reduce((a, b) => a + b, 0); Math.max(4, 9, 2); [...new Set([3, 1, 3])];
```

**Rust**
```rust
words.sort_by_key(|w| w.len());
words.sort_by(|a, b| b.len().cmp(&a.len()));
let total: i32 = [1, 2, 3].iter().sum(); let top = [4, 9, 2].iter().max();
```

**Go**
```go
sort.Slice(words, func(i, j int) bool { return len(words[i]) < len(words[j]) })
slices.Max([]int{4, 9, 2})
```

Python, JavaScript, Rust, dan Go semuanya memakai fungsi anonim (`lambda`, `=>`, `|w|`,
`func`); MeliLang belum punya, sehingga fungsinya harus didefinisikan dulu dengan nama. Di
JavaScript dan Go, pembandingnya mengembalikan angka atau `bool` tanpa pemeriksaan tipe saat
compile, sedangkan MeliLang memeriksa tipe fungsi itu sebelum program berjalan.

### Fungsi anonim, closure, `map`, `filter`, `reduce`

Fungsi anonim (lambda) ditulis `function(parameter) -> ekspresi`; badannya satu ekspresi dan
hasilnya adalah nilai ekspresi itu. Tipe parameter boleh dihilangkan bila konteksnya sudah
memberi tahu (argumen `map`, `filter`, `reduce`, `sort_by`, `min_by`, ..., atau `let f:
Function[i32 -> i32] be function(n) -> n * 2`); di tempat lain tipenya wajib ditulis. Badan lambda
membentang sejauh mungkin ke kanan sampai koma atau kurung penutup.

Lambda adalah closure yang **menangkap nilai**: ia menyalin variabel luar yang dipakainya pada saat
lambda dibuat, jadi mengubah `var` sesudahnya tidak mempengaruhi lambda, dan lambda tidak bisa
mengubah variabel luar. Ini sejalan dengan semantik nilai MeliLang, di mana `set` dan assign selalu
menyalin. Lambda yang dibuat di dalam fungsi boleh dipakai setelah fungsi itu selesai. Lambda
dicetak `<lambda>` oleh `show`.

Fungsi tingkat tinggi (`x` boleh `List` atau `Array`, hasilnya `List` baru):
`map(x, f)`, `filter(x, syarat)`, `reduce(x, awal, gabung)` (lipatan dari kiri dengan nilai awal,
jadi list kosong menghasilkan `awal`), serta `min_by(x, kunci)` dan `max_by(x, kunci)` yang
mengembalikan `Option` (`none` bila kosong; bila seri, yang pertama menang).

**MeliLang**
```text
let numbers: List[i32] be [1, 2, 3, 4, 5, 6]
let bonus be 10

show map(numbers, function(n) -> n * n)                       # [1, 4, 9, 16, 25, 36]
show filter(numbers, function(n) -> n % 2 is equal to 0)      # [2, 4, 6]
show reduce(numbers, 0, function(total, n) -> total + n)      # 21
show map(numbers, function(n) -> n + bonus)                   # [11, 12, 13, 14, 15, 16]

let names: List[String] be ["Ann", "Robert", "Li", "Rasmus", "Alejandro"]

show max_by(names, function(name) -> length(name))            # some("Alejandro")
show min_by(names, function(name) -> length(name))            # some("Li")

define function adder(k: i32) returns Function[i32 -> i32]:
    return function(n) -> n + k

show adder(5)(1)                                              # 6
```

**Python**
```python
[n * n for n in numbers]                  # atau list(map(lambda n: n * n, numbers))
[n for n in numbers if n % 2 == 0]
functools.reduce(lambda total, n: total + n, numbers, 0)
max(names, key=lambda name: len(name))
```

**JavaScript**
```javascript
numbers.map(n => n * n);
numbers.filter(n => n % 2 === 0);
numbers.reduce((total, n) => total + n, 0);
names.reduce((a, b) => (b.length > a.length ? b : a));
```

**Rust**
```rust
numbers.iter().map(|n| n * n).collect::<Vec<_>>();
numbers.iter().filter(|n| *n % 2 == 0).collect::<Vec<_>>();
numbers.iter().fold(0, |total, n| total + n);
names.iter().max_by_key(|name| name.len());
```

**Go**
```go
// Go tidak punya map/filter/reduce bawaan; biasanya ditulis dengan loop, atau dengan paket slices dan fungsi generik buatan sendiri.
slices.MaxFunc(names, func(a, b string) int { return cmp.Compare(len(a), len(b)) })
```

Python dan JavaScript menangkap *variabel* (lambda melihat nilai terbaru), Rust meminjam atau
memindahkan variabel, sedangkan MeliLang menyalin *nilainya* saat lambda dibuat. Lambda dengan
`->` hanya berisi satu ekspresi seperti `lambda` Python; untuk badan yang lebih panjang, lihat
bagian berikutnya.

### Lambda berblok, lambda rekursif, `for_each`, `any`, `all`, `flat_map`, `zip_with`

Lambda dengan beberapa pernyataan ditulis `function(parameter: tipe) returns tipe:` diikuti blok
berindentasi, seperti `define function`. Di dalamnya boleh ada `var`, `when`, `repeat`, `match`, dan
`return`; `return` hanya keluar dari lambda itu, dan `break`/`continue` hanya berlaku untuk
perulangan di dalam lambda yang sama. Karena MeliLang berbasis indentasi, bentuk berblok hanya boleh
menjadi **seluruh nilai** dari `let`, `var`, `set`, atau `return`; untuk memberikannya ke `map` dan
kawan-kawan, simpan dulu di variabel. Bentuk `->` tetap boleh di mana saja.

Tipe parameter dan `returns` boleh dihilangkan bila konteks (mis. `let f: Function[i32 -> i32] be
function(n):`) sudah memberi tahu. Tanpa `returns` dan tanpa konteks, hasilnya `nothing`.

Variabel luar yang ditangkap bersifat baca-saja di dalam lambda: `set x to ...` atau
`append(xs, ...)` pada variabel dari luar adalah galat saat kompilasi (`CannotChangeCapturedVariable`),
karena lambda hanya memegang salinan. Variabel yang dibuat di dalam lambda bebas diubah.

Lambda boleh diberi nama, `function fact(n: i32) returns i32:`. Nama itu hanya terlihat di dalam
badannya dan menunjuk ke lambda itu sendiri, jadi lambda bisa memanggil dirinya (batas kedalaman
panggilan 1000 tetap berlaku). `show` mencetak `<lambda fact>`.

Fungsi list baru (`x` boleh `List` atau `Array`):
`for_each(x, f)` memanggil `f: Function[T -> nothing]` untuk tiap elemen (dipakai sebagai
pernyataan); `any(x, syarat)` dan `all(x, syarat)` berhenti begitu jawabannya pasti (list kosong:
`false` untuk `any`, `true` untuk `all`); `flat_map(x, f)` dengan `f: Function[T -> List[U]]`
menggabungkan semua hasil menjadi satu `List[U]`; `zip_with(a, b, f)` memanggil `f` pada pasangan
elemen sejajar dan menghasilkan `List[R]`, dengan galat saat jalan bila panjang kedua list berbeda.
(`zip` yang menghasilkan pasangan menunggu tuple atau struct.)

**MeliLang**
```text
let grade: Function[i32 -> String] be function(score):
    when score is greater than 79:
        return "A"
    when score is greater than 59:
        return "B"
    return "C"

show map([95, 70, 30], grade)                                  # ["A", "B", "C"]

let factorial be function fact(n: i32) returns i32:
    when n is less than 2:
        return 1
    return n * fact(n - 1)

show factorial(5)                                              # 120

define function say(n: i32):
    show n

let numbers: List[i32] be [1, 2, 3, 4]

for_each(numbers, say)                                         # 1 2 3 4, satu per baris
show any(numbers, function(n) -> n is greater than 3)          # true
show all(numbers, function(n) -> n is greater than 3)          # false
show flat_map(numbers, function(n) -> [n, n * 10])             # [1, 10, 2, 20, 3, 30, 4, 40]
show zip_with(numbers, [10, 20, 30, 40], function(a, b) -> a + b)   # [11, 22, 33, 44]
```

**Python**
```python
# `lambda` Python hanya satu ekspresi; untuk banyak baris dipakai `def`
def grade(score):
    if score > 79: return "A"
    if score > 59: return "B"
    return "C"

any(n > 3 for n in numbers)
all(n > 3 for n in numbers)
[y for n in numbers for y in (n, n * 10)]
[a + b for a, b in zip(numbers, [10, 20, 30, 40])]
```

**JavaScript**
```javascript
const grade = (score) => {
  if (score > 79) return "A";
  if (score > 59) return "B";
  return "C";
};
const fact = function f(n) { return n < 2 ? 1 : n * f(n - 1); };   // nama hanya terlihat di dalam

numbers.forEach(say);
numbers.some(n => n > 3);
numbers.every(n => n > 3);
numbers.flatMap(n => [n, n * 10]);
numbers.map((a, i) => a + other[i]);
```

**Rust**
```rust
let grade = |score: i32| -> &str { if score > 79 { "A" } else if score > 59 { "B" } else { "C" } };
// Closure Rust tidak bisa memanggil dirinya; biasanya dipakai fungsi bernama atau fn pointer.

numbers.iter().for_each(|n| say(*n));
numbers.iter().any(|n| *n > 3);
numbers.iter().all(|n| *n > 3);
numbers.iter().flat_map(|n| [*n, *n * 10]);
numbers.iter().zip(other.iter()).map(|(a, b)| a + b);
```

**Go**
```go
// Go punya function literal dengan badan penuh, tetapi tidak ada any/all/flat_map bawaan.
grade := func(score int) string { /* ... */ }
var fact func(n int) int
fact = func(n int) int { if n < 2 { return 1 }; return n * fact(n - 1) }
slices.ContainsFunc(numbers, func(n int) bool { return n > 3 })   // semacam any
```

Dibanding bahasa lain, lambda MeliLang tidak bisa mengubah variabel luar (Python butuh `nonlocal`,
JavaScript dan Go mengubahnya begitu saja, Rust meminjamnya sebagai `FnMut`). Aturan ini membuat
hasil lambda hanya bergantung pada argumennya dan nilai yang disalinnya, bukan pada urutan
pemanggilan.

### Struct, tuple, `zip`, `enumerate`, `take`, `drop`

Struct mengelompokkan nilai bernama. Ia didefinisikan di tingkat atas program (tidak di dalam
fungsi atau blok), boleh dipakai sebelum definisinya, dan dibuat dengan **nama field** (urutan
bebas, semua field wajib ada): `Point(x: 1.0, y: 2.0)`. Field dibaca dengan `p.x` dan diubah dengan
`set p.x to ...`; `set` boleh menembus campuran field dan indeks, mis. `set garis.akhir.x to 1.0`
atau `set titik[2].y to 0.0`. Fungsi list pengubah juga menerima field sebagai target:
`append(tas.isi, 1)`. Struct tidak boleh memuat dirinya sendiri (langsung maupun lewat `List`).

Tuple mengelompokkan dua nilai atau lebih menurut posisi: tipe `(i32, String)`, literal `(1, "a")`, akses `t.0` dan `t.1` (bersarang `t.0.1`). Berguna untuk fungsi yang mengembalikan beberapa nilai. Tuple dan struct berperilaku sebagai nilai: assign dan argumen fungsi menyalin (penyalinan ditunda sampai ada yang berubah), dan lambda menangkap salinannya. Keduanya dapat dibandingkan dengan `is equal to` bila semua isinya dapat dibandingkan, tidak punya urutan, dan dicetak `Point(x: 1.0, y: 2.0)` serta `(1, "a")`. Keduanya juga bisa
diurai dan dicocokkan; lihat "Pola untuk tuple dan struct" di bawah.

`zip(a, b)` menghasilkan `List[(A, B)]` dan galat saat jalan bila panjang berbeda;
`enumerate(x)` menghasilkan `List[(i32, T)]` dari 0; `take(x, n)` dan `drop(x, n)` mengambil atau
membuang `n` elemen pertama (`n` lebih besar dari panjang tidak apa-apa, negatif adalah galat).
Semuanya menghasilkan `List` baru dan menerima `List` atau `Array`.

**MeliLang**
```text
define struct Point:
    x: f32
    y: f32

var p be Point(x: 1.0, y: 2.0)
let copy be p

set p.x to 5.0

show p                                   # Point(x: 5.0, y: 2.0)
show copy                                # Point(x: 1.0, y: 2.0)

let pair: (i32, String) be (1, "a")

show pair.1                              # a

let names: List[String] be ["Ann", "Bo"]
let ages: List[i32] be [30, 40]

show zip(names, ages)                    # [("Ann", 30), ("Bo", 40)]
show enumerate(names)                    # [(0, "Ann"), (1, "Bo")]
show take(ages, 1)                       # [30]
show drop(ages, 1)                       # [40]
```

**Python**
```python
from dataclasses import dataclass

@dataclass
class Point:
    x: float
    y: float

p = Point(x=1.0, y=2.0)
copy = p                      # alias: p dan copy menunjuk objek yang sama!
pair = (1, "a")
list(zip(names, ages))
list(enumerate(names))
ages[:1]
ages[1:]
```

**JavaScript**
```javascript
let p = { x: 1.0, y: 2.0 };
const copy = p;               // alias juga
const pair = [1, "a"];
names.map((n, i) => [n, ages[i]]);
names.map((n, i) => [i, n]);
ages.slice(0, 1);
ages.slice(1);
```

**Rust**
```rust
#[derive(Clone, PartialEq, Debug)]
struct Point { x: f32, y: f32 }

let mut p = Point { x: 1.0, y: 2.0 };
let copy = p.clone();
let pair: (i32, &str) = (1, "a");
names.iter().zip(ages.iter());
names.iter().enumerate();
ages.iter().take(1);
ages.iter().skip(1);
```

**Go**
```go
type Point struct{ X, Y float32 }

p := Point{X: 1.0, Y: 2.0}
copy := p                     // struct disalin, seperti di MeliLang
// Go tidak punya tuple; dua nilai dikembalikan sebagai (int, string).
// Tidak ada zip/enumerate bawaan; dipakai `for i, n := range names`.
ages[:1]
ages[1:]
```

Struct MeliLang paling dekat dengan struct Go atau Rust (nilai yang disalin), bukan dengan objek
Python atau JavaScript yang berbagi referensi. Dibanding Rust, tidak ada `impl` (method),
generik, atau `derive`: perbandingan sudah ikut otomatis.

### Pencocokan pola: `match`

`match` memeriksa `Option` atau `Result` dan menjalankan satu `case` yang cocok, tanpa
`is_some` lalu `unwrap`. Pola yang ada: `some(nama)`, `none`, `ok(nama)`, `fail(nama)`, dan `_`
(cocok dengan apa saja). `nama` hanya dikenal di dalam `case`-nya dan tidak bisa diubah; untuk
`fail(nama)` tipenya `String`. Semua kemungkinan harus tercakup, atau ditutup dengan `case _:`
(harus paling akhir); kalau tidak, `meli check` menolak programnya sebelum berjalan. Nilai yang
dicocokkan dihitung sekali. `match` adalah pernyataan, bukan ekspresi; `return`, `break`, dan
`continue` boleh dipakai di dalam `case`. `match` dan `case` sekarang kata cadangan.

**MeliLang**
```text
let age: Option[i32] be try_to_i32("42")

match age:
    case some(n):
        show f"umur {n}"
    case none:
        show "bukan angka"

let file: Result[String] be try_read_file("missing.txt")

match file:
    case ok(text):
        show text
    case fail(message):
        show f"gagal: {message}"
```

**Python 3.10+**
```python
match age:
    case int(n):
        print(f"umur {n}")
    case None:
        print("bukan angka")

try:
    text = open("missing.txt").read()
    print(text)
except OSError as e:
    print(f"gagal: {e}")
```

**Rust**
```rust
match age {
    Some(n) => println!("umur {}", n),
    None => println!("bukan angka"),
}

match std::fs::read_to_string("missing.txt") {
    Ok(text) => println!("{}", text),
    Err(message) => println!("gagal: {}", message),
}
```

**JavaScript** dan **Go** tidak punya `match`; yang paling dekat adalah `switch` atau `if`, dan
keduanya tidak memeriksa apakah semua kemungkinan sudah ditangani. Di MeliLang dan Rust, lupa
satu kasus adalah error sebelum program berjalan.

### Pola untuk tuple dan struct

Pola boleh bersarang. Di dalam pola, sebuah nama mengikat bagian nilainya, `_` mengabaikannya:
`(a, b)` untuk tuple, `Point(x: a, y: b)` untuk struct (field boleh dihilangkan atau diurutkan
bebas; yang hilang dianggap `_`), dan `some(...)`, `ok(...)`, `fail(...)` menerima pola apa saja,
misalnya `some((a, b))`. Nama telanjang tidak boleh berdiri sendiri sebagai `case`; pakai `_`.
Kelengkapan dihitung sampai ke dalam pola, jadi `case (some(a), c)` bersama `case (none, c)`
sudah mencakup semuanya. Tidak ada pola literal (`case 0:`), pola rentang, atau penjaga.

Pola juga bisa dipakai untuk menguraikan: `let (a, b) be pair`, `var (a, b) be pair`,
`let Point(x: a, y: b) be p`, dan `repeat for each (i, name) in enumerate(names):`. Polanya harus
selalu cocok (`let some(x) be o` ditolak), tanpa anotasi tipe, dan `let` tidak bisa diubah
sedangkan `var` bisa. Satu nama tidak boleh muncul dua kali dalam satu pola.

**MeliLang**
```text
let pair be (1, "a")
let (n, s) be pair

let result: Option[(i32, String)] be some((1, "first"))

match result:
    case some((number, label)):
        show f"{number} is {label}"
    case none:
        show "nothing"

repeat for each (i, name) in enumerate(["Ann", "Bo"]):
    show f"{i}: {name}"
```

**Python 3.10+**
```python
n, s = pair

match result:
    case (number, label):
        print(f"{number} is {label}")
    case None:
        print("nothing")

for i, name in enumerate(["Ann", "Bo"]):
    print(f"{i}: {name}")
```

**Rust**
```rust
let (n, s) = pair;

match result {
    Some((number, label)) => println!("{} is {}", number, label),
    None => println!("nothing"),
}

for (i, name) in ["Ann", "Bo"].iter().enumerate() {
    println!("{}: {}", i, name);
}
```

**JavaScript** menguraikan dengan `const [n, s] = pair;` dan `for (const [i, name] of
names.entries())`, tetapi tidak punya `match`. **Go** mengembalikan beberapa nilai dengan
`n, s := f()` dan `for i, name := range names`, tanpa pola bersarang. Hanya MeliLang dan Rust
memeriksa kelengkapan pola sebelum program berjalan.

### Input dan file

`ask(prompt)` mencetak prompt, lalu membaca satu baris dari keyboard sebagai `String`.
`to_i32(s)` dan `to_f32(s)` mengubah teks menjadi angka. Teks yang bukan angka, atau input yang
sudah habis, menghentikan program dengan error runtime (exit code 2); MeliLang belum punya
`Option` atau `Result`. File dibaca dan ditulis seutuhnya sebagai teks: `read_file`,
`write_file` (menimpa), `append_file` (menambah), dan `file_exists`. Path relatif terhadap
folder tempat `meli` dijalankan. `meli check` tidak pernah membaca atau menulis apa pun.

**MeliLang**
```text
let name be ask("Name: ")
let age be to_i32(ask("Age: "))

write_file("notes.txt", f"{name} is {age}\n")
append_file("notes.txt", "done\n")

when file_exists("notes.txt"):
    show read_file("notes.txt")
```

**Python**
```python
name = input("Name: ")
age = int(input("Age: "))

with open("notes.txt", "w") as f:
    f.write(f"{name} is {age}\n")
with open("notes.txt", "a") as f:
    f.write("done\n")

import os
if os.path.exists("notes.txt"):
    print(open("notes.txt").read())
```

**JavaScript (Node.js)**
```javascript
const fs = require("fs");
const readline = require("readline/promises");

const rl = readline.createInterface({ input: process.stdin, output: process.stdout });
const name = await rl.question("Name: ");
const age = parseInt(await rl.question("Age: "), 10);

fs.writeFileSync("notes.txt", `${name} is ${age}\n`);
fs.appendFileSync("notes.txt", "done\n");

if (fs.existsSync("notes.txt")) {
  console.log(fs.readFileSync("notes.txt", "utf8"));
}
```

**Rust**
```rust
use std::{fs, io::{self, Write}};

let mut name = String::new();
print!("Name: ");
io::stdout().flush()?;
io::stdin().read_line(&mut name)?;
let name = name.trim();

fs::write("notes.txt", format!("{name}\n"))?;
```

**Go**
```go
reader := bufio.NewReader(os.Stdin)
fmt.Print("Name: ")
name, _ := reader.ReadString('\n')

os.WriteFile("notes.txt", []byte(name), 0644)
data, _ := os.ReadFile("notes.txt")
fmt.Println(string(data))
```

### Tensor dan perkalian matriks

Ini bagian yang tidak ada di bahasa lain di atas. Bentuk (shape) tensor adalah bagian dari tipe,
sehingga kesalahan bentuk ditemukan sebelum program berjalan.

**MeliLang**
```text
let m: Tensor[f32, 2, 2] be [[1.0, 2.0], [3.0, 4.0]]
let v: Tensor[f32, 2, 1] be [[1.0], [1.0]]

show m @ v               # [[3.0], [7.0]]
show m * 2.0             # [[2.0, 4.0], [6.0, 8.0]]
```

**Python (NumPy)**
```python
import numpy as np

m = np.array([[1.0, 2.0], [3.0, 4.0]])
v = np.array([[1.0], [1.0]])

print(m @ v)
print(m * 2.0)
```

Jika bentuknya tidak cocok, NumPy baru gagal saat baris itu dijalankan (`ValueError`), mungkin
setelah berjam-jam pelatihan. MeliLang menolaknya sebelum program mulai:

```text
error: cannot multiply Tensor[f32, 2, 2] by Tensor[f32, 3, 1]: the inner dimensions 2 and 3 differ
```

Python, JavaScript, Rust, dan Go tidak punya tipe tensor bawaan. Rust dan Go memakai library
eksternal, dan bentuknya baru dicek saat berjalan.

### Ringkasan perbedaan

| | MeliLang | Python | JavaScript | Rust | Go |
|---|---|---|---|---|---|
| Blok | titik dua dan indentasi | titik dua dan indentasi | `{ }` | `{ }` | `{ }` |
| Akhir pernyataan | baris baru | baris baru | `;` (opsional) | `;` | baris baru |
| Tipe | statis, parameter wajib bertipe | dinamis | dinamis | statis | statis |
| Ubah variabel | `set x to ...` | `x = ...` | `x = ...` | `x = ...` | `x = ...` |
| Tidak bisa diubah | `let`, `define` | tidak ada | `const` | default | `const` |
| Cetak | `show x` | `print(x)` | `console.log(x)` | `println!` | `fmt.Println` |
| `i32` dengan `f32` | error | otomatis | otomatis | error | error |
| `10 / 3` | `3` | `3.333...` | `3.333...` | `3` | `3` |
| Perbandingan | kata (`is equal to`) | simbol | simbol | simbol | simbol |
| Array | tetap, ukuran di tipe, disalin | list dinamis, dibagi | dinamis, dibagi | `[T; N]`, disalin | `[N]T`, disalin |
| Perkalian matriks | `@`, bentuk dicek di kompilasi | `@` (NumPy), dicek saat jalan | tidak ada | library | library |
| Titik masuk | tidak ada `main` | tidak ada `main` | tidak ada `main` | `fn main` | `func main` |

### Yang belum terdapat di MeliLang

- Literal string atau kurung kurawal di dalam `{...}` pada interpolasi (taruh dulu di variabel), dan perbandingan urutan string (`is less than`).
- Operasi folder dan hapus file.
- Pola literal, pola rentang, pola `or`, dan penjaga (`case 0:`, `case x when ...`) di `match`, `match` sebagai ekspresi, operator perambatan galat (`?`), tipe galat buatan sendiri (`Result[T, E]`), `map`, dan `and_then`.
- Lambda berblok sebagai argumen langsung (simpan dulu di variabel) dan `if` sebagai ekspresi.
- Method (`p.panjang()`), struct generik, struct rekursif, nilai bawaan field.
- Konversi tipe eksplisit antara `i32` dan `f32`.
- Modul bawaan. Baris `use ml` hanya mencatat nama modul.

## Cara kerja

```text
source → lexer → parser → name resolution → type checker → interpreter
```

| Folder | Isi |
|---|---|
| `src/lexer` | scanner: karakter menjadi token, termasuk indentasi |
| `src/parser` | token menjadi AST, dengan pemulihan error per statement |
| `src/ast` | definisi AST |
| `src/semantic` | name resolution, mutability, dan type checker (termasuk shape tensor) |
| `src/interpreter` | interpreter tree-walking |
| `src/diagnostic.rs`, `src/cli.rs`, `src/driver.rs` | pesan error, perintah `meli`, dan alur kompilasi |
| `tests/` | tes integrasi untuk setiap tahap |
| `examples/` | program contoh `.mlg` |
| `docs/` | spesifikasi bahasa, sintaks formal, struktur AST, analisis semantik, runtime dan CLI |

## Pengembangan

```bash
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
```

CI (GitHub Actions) menjalankan ketiganya, lalu menjalankan semua program di `examples/`.

## Status tahap

| Tahap | Isi | Status |
|---|---|---|
| 1-2 | lexer | selesai |
| 3 | parser dan AST | selesai |
| 4 | name resolution dan mutability | selesai |
| 5 | type checker dasar | selesai |
| 6 | CLI, diagnostik, interpreter | selesai |
| 7 | array | selesai |
| 8 | tensor dan `@` | selesai |
| 9 | pemulihan error di parser | selesai |
| 10 | README, CI, rapi-rapi | selesai |
| 11 | fungsi bawaan ML (`zeros`, `ones`, `transpose`, `sum`, `relu`, `exp`) | selesai |
| 12 | `break` dan `continue` | selesai |
| 13 | string: `+`, `text()`, `length()`, interpolasi `f"..."` | selesai |
| 14 | input (`ask`, `to_i32`, `to_f32`) dan file (`read_file`, `write_file`, `append_file`, `file_exists`) | selesai |
| 15 | `List[T]`, `[]`, `append`, `split`, `join`, `lines`, `read_lines`, `write_lines` | selesai |
| 16 | `Option[T]`, `Result[T]`, `some`/`none`/`ok`/`fail`, `unwrap`, `try_...`, `first`/`last`/`pop` | selesai |
| 17 | `match` / `case` untuk `Option` dan `Result`, dengan pemeriksaan kelengkapan | selesai |
| 18 | `remove_at`, `insert_at`, `contains`, `index_of`, `slice`; `append`/`pop` pada `xs[i]` | selesai |
| 19 | `sort`, `reverse`, `sorted`, `reversed`, `extend`; `Array[List[T], N]` | selesai |
| 20 | Fungsi sebagai nilai (`Function[A -> R]`), `sort_by`/`sort_with`, `sum`/`min`/`max`/`count`/`unique` untuk list | selesai |
| 21 | Lambda (`function(n) -> ...`), closure (menangkap nilai), `map`, `filter`, `reduce`, `min_by`, `max_by`, fungsi tanpa hasil sebagai nilai | selesai |
| 22 | Lambda berblok (`function(n) returns T:`), lambda bernama dan rekursif, variabel tangkapan baca-saja, `for_each`, `any`, `all`, `flat_map`, `zip_with` | selesai |
| 23 | `struct` (`define struct`, `Point(x: 1.0)`, `p.x`, `set p.x to`), tuple (`(i32, String)`, `t.0`), `zip`, `enumerate`, `take`, `drop` | selesai |
| 24 | Pola bersarang di `match`, penguraian tuple dan struct (`let (a, b) be ...`, `repeat for each (i, x) in ...`) | selesai |
| 25 | `when kondisi then a otherwise b` sebagai ekspresi, kata cadangan `then` | tahap selanjutnya |

## Lisensi

[Apache-2.0](LICENSE)