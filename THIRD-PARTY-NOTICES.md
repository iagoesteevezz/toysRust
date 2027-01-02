# Third-party notices

## Microsoft PowerToys

Parts of this project are ported from https://github.com/microsoft/PowerToys, under this license:

    The MIT License

    Copyright (c) Microsoft Corporation. All rights reserved.

    Permission is hereby granted, free of charge, to any person obtaining a copy
    of this software and associated documentation files (the "Software"), to deal
    in the Software without restriction, including without limitation the rights
    to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
    copies of the Software, and to permit persons to whom the Software is
    furnished to do so, subject to the following conditions:

    The above copyright notice and this permission notice shall be included in
    all copies or substantial portions of the Software.

    THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
    IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
    FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
    AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
    LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
    OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
    THE SOFTWARE.

## PowerToys' translations

The texts in `assets/strings` are those of Microsoft PowerToys and its official translations, taken
from its repository (English) and from the resource files of PowerToys 0.103 (the other languages,
and the texts of its windows). Copyright (c) Microsoft Corporation. They are part of PowerToys and
are used under the MIT License above. The icons in `assets/run` are those of the
plugins of PowerToys Run, and `assets/run/windows_settings.tsv` is made from the list of its Windows
Settings plugin, under the same license.

The shortcut lists in `assets/shortcuts` are the ones PowerToys installs for Shortcut Guide.

## PowerToys' pictures

The icons in `assets/icons` (and their copies in `docs/site/icons`) are those of the settings window of Microsoft PowerToys, and the ones in
`assets/modules` are its pictures of the utilities, made smaller. Copyright (c) Microsoft
Corporation, used under the MIT License above. `HotCorners`, `MicMute`, `AudioSwitch`, `ActiveWindow` and `KeysOnScreen` are ToysRust's own.

## Command Palette extension SDK

`assets/cmdpal/Microsoft.CommandPalette.Extensions.winmd` comes from Microsoft PowerToys, and
`src/cmdpal/sdk.rs` is generated from it; both are under the PowerToys license above.

## What runs the plugins of PowerToys Run

`plugins/` has the projects of Microsoft PowerToys its community plugins are made against, under the PowerToys license above.
The program carries them built, with these libraries:

- LazyCache, Copyright 2014 - 2018 Alastair Crabtree. Microsoft.Data.Sqlite, Microsoft.Xaml.Behaviors.Wpf and C#/WinRT, © Microsoft Corporation.
  System.IO.Abstractions, Copyright © Tatham Oddie & friends 2010-2026. Testably.Abstractions, Copyright (c) 2024 - 2026 Testably. All under the MIT License, the same text as above.
- Microsoft.Extensions.*, © Microsoft Corporation, and SQLitePCLRaw, Copyright 2014-2024 SourceGear, LLC, under the Apache License 2.0: see `plugins/LICENSE-APACHE-2.0.txt`. SQLite itself is in the public domain.
- NLog, under this license:

    Copyright (c) 2004-2026 NLog Project - https://nlog-project.org/

    All rights reserved.

    Redistribution and use in source and binary forms, with or without
    modification, are permitted provided that the following conditions
    are met:

    * Redistributions of source code must retain the above copyright notice,
      this list of conditions and the following disclaimer.

    * Redistributions in binary form must reproduce the above copyright notice,
      this list of conditions and the following disclaimer in the documentation
      and/or other materials provided with the distribution.

    * Neither the name of Jaroslaw Kowalski nor the names of its
      contributors may be used to endorse or promote products derived from this
      software without specific prior written permission.

    THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
    AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
    IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
    ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE
    LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
    CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
    SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
    INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
    CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
    ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF
    THE POSSIBILITY OF SUCH DAMAGE.

.NET itself is not part of the program: Microsoft serves it, under its own license.

## Gabarito

The font of the website, `docs/site/gabarito.woff2`. Copyright 2023 The Gabarito Project Authors, SIL Open Font License 1.1:
see `docs/site/OFL.txt`.

## Samtix

Drop Shelf tells a drag from other uses of the mouse in the way of [Samtix](https://github.com/samt-qa/Samtix), MIT License.
Copyright (c) 2026 Samtix Software Solutions and Samtix contributors.

    Permission is hereby granted, free of charge, to any person obtaining a copy
    of this software and associated documentation files (the "Software"), to deal
    in the Software without restriction, including without limitation the rights
    to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
    copies of the Software, and to permit persons to whom the Software is
    furnished to do so, subject to the following conditions:

    The above copyright notice and this permission notice shall be included in all
    copies or substantial portions of the Software.

    THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
    IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
    FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
    AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
    LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
    OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
    SOFTWARE.
