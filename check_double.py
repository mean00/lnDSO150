#!/usr/bin/env python3
import os
import sys
import subprocess

OBJ_EXTENSIONS = [".o", ".obj", ".elf", ".axf"]

# Double-precision math functions (base names)
DOUBLE_MATH_BASENAMES = [
    "sin",
    "cos",
    "tan",
    "atan",
    "asin",
    "acos",
    "exp",
    "log",
    "log10",
    "pow",
    "sqrt",
]

# Low-level double-related AEABI helpers
DOUBLE_AEABI_PREFIXES = [
    "__aeabi_d",
    "__aeabi_cd",
    "__aeabi_ld",
]

# Float <-> Double conversion functions
CONVERSION_SYMBOLS = [
    "__aeabi_f2d",
    "__aeabi_d2f",
    "__aeabi_cf",
    "__aeabi_cd",
]


def is_object_file(filename):
    return any(filename.endswith(ext) for ext in OBJ_EXTENSIONS)


def run_cmd(cmd):
    try:
        return subprocess.run(
            cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True
        ).stdout
    except Exception as e:
        return f"ERROR: {e}"


def demangle(symbol):
    try:
        out = subprocess.run(
            ["c++filt", symbol],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )
        return out.stdout.strip()
    except:
        return symbol


def extract_symbol_from_line(line):
    parts = line.split()
    if not parts:
        return None
    return parts[-1]


def is_double_aeabi(symbol):
    return any(symbol.startswith(p) for p in DOUBLE_AEABI_PREFIXES)


def is_conversion_symbol(symbol):
    return any(symbol.startswith(p) for p in CONVERSION_SYMBOLS)


def is_double_math_symbol(symbol, demangled):
    # 1) Exact C symbol: sin, cos, tan, etc. (optionally with @plt / @GLIBC)
    base = symbol.split("@", 1)[0]
    if base in DOUBLE_MATH_BASENAMES:
        return True

    # 2) Demangled C++ function: foo::tan(double), tan(double), etc.
    if demangled:
        dem_base = demangled.split("(", 1)[0]
        dem_base = dem_base.split("::")[-1]
        if dem_base in DOUBLE_MATH_BASENAMES:
            # Optional: require double in signature to be stricter
            if "double" in demangled:
                return True

    return False


def scan_symbols(objdump_path, filepath):
    output = run_cmd([objdump_path, "-t", filepath])
    results = []

    for line in output.splitlines():
        symbol = extract_symbol_from_line(line)
        if not symbol:
            continue

        dem = demangle(symbol)

        category = None
        if is_conversion_symbol(symbol):
            category = "FLOAT/DOUBLE CONVERSION"
        elif is_double_aeabi(symbol):
            category = "DOUBLE MATH (AEABI)"
        elif is_double_math_symbol(symbol, dem):
            category = "DOUBLE MATH"

        if category:
            results.append((category, symbol, dem, line.strip()))

    return results


def scan_folder(objdump_path, root_folder):
    report = {}

    for root, _, files in os.walk(root_folder):
        for f in files:
            if is_object_file(f):
                fullpath = os.path.join(root, f)
                findings = scan_symbols(objdump_path, fullpath)
                if findings:
                    report[fullpath] = findings

    return report


def main():
    if len(sys.argv) != 3:
        print(
            "Usage: python3 scan_double_math.py <folder> <path_to_arm-none-eabi-objdump>"
        )
        sys.exit(1)

    folder = sys.argv[1]
    objdump = sys.argv[2]

    print(f"Scanning folder: {folder}")
    print(f"Using objdump: {objdump}\n")

    report = scan_folder(objdump, folder)

    if not report:
        print("✅ No double-precision math or float/double conversions found.")
        return

    print("⚠️ Potential double usage / conversions detected:\n")

    for filepath, findings in report.items():
        print(f"File: {filepath}")
        for category, raw, demangled, line in findings:
            print(f"  - [{category}]")
            print(f"      raw symbol: {raw}")
            print(f"      demangled : {demangled}")
            print(f"      line      : {line}")
        print()


if __name__ == "__main__":
    main()
