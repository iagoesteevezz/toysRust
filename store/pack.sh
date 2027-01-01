# Makes the package for the Microsoft Store, which signs it: bash store/pack.sh <toysrust.exe> <x64|arm64> <folder of makeappx and makepri>
# They come with the Windows SDK, or in the NuGet package Microsoft.Windows.SDK.BuildTools.
set -eu
tools=$(cygpath -u "$3"); exe=$(realpath "$1")
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
out=$PWD/target/store; dir=$out/$2
rm -rf "$dir"; mkdir -p "$dir/images"
cp "$exe" "$dir/toysrust.exe"; cp store/images/*.png "$dir/images/"
# The program writes it beside itself when it is missing, and here it could not.
cp assets/cmdpal/Microsoft.CommandPalette.Extensions.winmd "$dir/"
sed "s/VERSION\.0/$version.0/; s/\"ARCH\"/\"$2\"/" store/AppxManifest.xml > "$dir/AppxManifest.xml"
export MSYS2_ARG_CONV_EXCL='*'
# The index of the icons by size.
"$tools/makepri" createconfig /o /cf "$(cygpath -w "$out/pri.xml")" /dq en-US > /dev/null
"$tools/makepri" new /o /pr "$(cygpath -w "$dir")" /cf "$(cygpath -w "$out/pri.xml")" /mn "$(cygpath -w "$dir/AppxManifest.xml")" /of "$(cygpath -w "$dir/resources.pri")" > /dev/null
"$tools/makeappx" pack /o /d "$(cygpath -w "$dir")" /p "$(cygpath -w "$out/toysrust-$version-$2.msix")" | tail -2
