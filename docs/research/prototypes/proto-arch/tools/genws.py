# Generates two synthetic Rust workspaces with identical code: "mono" (1 crate, 12 modules) and
# "split" (core + 10 subsystem crates + app). Synthetic code; not representative of real engine code.
import os, sys, shutil
root = sys.argv[1]
NMOD, NFN = 11, 90   # 11 modules (core + 10 subsystems), 90 fn groups each (~25 lines per group)
def module_src(m, uses_core):
    L = []
    pre = "crate::m0::" if not uses_core else "core0::"
    if m == 0: pre = ""
    L.append("#![allow(dead_code, unused)]")
    for i in range(NFN):
        L.append(f"""
#[derive(Clone, Copy, Debug, Default)]
pub struct S{m}_{i} {{ pub a: f32, pub b: u32, pub c: [f32; 4] }}
impl S{m}_{i} {{
    pub fn step(&mut self, dt: f32) -> f32 {{
        let mut acc = 0.0f32;
        for k in 0..4 {{ self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + {i}.0); acc += self.c[k]; }}
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add({i});
        acc
    }}
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 {{ f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }}
}}
pub fn f{m}_{i}(xs: &[f32], b: u32) -> f32 {{
    let mut s = S{m}_{i}::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() {{ s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * {i}.0 + b as f32); }}
    t
}}""")
    if m != 0:
        L.append(f"pub fn run{m}(xs: &[f32]) -> f32 {{ let mut t = 0.0; " + " ".join(f"t += f{m}_{i}(xs, {i}) + {pre}f0_{i}(xs, {i});" for i in range(NFN)) + " t }")
    else:
        L.append("pub fn run0(xs: &[f32]) -> f32 { let mut t = 0.0; " + " ".join(f"t += f0_{i}(xs, {i});" for i in range(NFN)) + " t }")
    return "\n".join(L) + "\n"
prof = '[profile.dev]\ndebug = "line-tables-only"\n'
# mono
d = os.path.join(root, "mono"); shutil.rmtree(d, ignore_errors=True); os.makedirs(d + "/src")
open(d + "/Cargo.toml", "w").write('[package]\nname="mono"\nversion="0.1.0"\nedition="2024"\n' + prof)
main = "\n".join(f"mod m{m};" for m in range(NMOD)) + "\nfn main() { let xs = vec![1.0f32; 16]; let mut t = 0.0; " + " ".join(f"t += m{m}::run{m}(&xs);" for m in range(NMOD)) + " println!(\"{t}\"); }\n"
open(d + "/src/main.rs", "w").write(main)
for m in range(NMOD): open(d + f"/src/m{m}.rs", "w").write(module_src(m, False))
# split
d = os.path.join(root, "split"); shutil.rmtree(d, ignore_errors=True); os.makedirs(d)
members = [f"core0"] + [f"sub{m}" for m in range(1, NMOD)] + ["app"]
open(d + "/Cargo.toml", "w").write('[workspace]\nresolver="3"\nmembers=[' + ",".join(f'"{x}"' for x in members) + ']\n' + prof)
for m in range(NMOD):
    name = "core0" if m == 0 else f"sub{m}"
    os.makedirs(f"{d}/{name}/src")
    deps = "" if m == 0 else 'core0 = { path = "../core0" }\n'
    open(f"{d}/{name}/Cargo.toml", "w").write(f'[package]\nname="{name}"\nversion="0.1.0"\nedition="2024"\n[dependencies]\n{deps}')
    open(f"{d}/{name}/src/lib.rs", "w").write(module_src(m, True))
os.makedirs(f"{d}/app/src")
open(f"{d}/app/Cargo.toml", "w").write('[package]\nname="app"\nversion="0.1.0"\nedition="2024"\n[dependencies]\n' + "".join(f'{("core0" if m==0 else "sub%d"%m)} = {{ path = "../{("core0" if m==0 else "sub%d"%m)}" }}\n' for m in range(NMOD)))
open(f"{d}/app/src/main.rs", "w").write("fn main() { let xs = vec![1.0f32; 16]; let mut t = 0.0; " + " ".join(f"t += {('core0' if m==0 else 'sub%d'%m)}::run{m}(&xs);" for m in range(NMOD)) + " println!(\"{t}\"); }\n")
print("ok")
