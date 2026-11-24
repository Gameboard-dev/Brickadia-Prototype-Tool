# Third-party code

Brickloft's own code is under its [LICENSE](LICENSE). One part of it is
translated from another project and keeps that project's licence.

## geometrize-lib

The Canvas's Geometrize style redraws a picture as flat-colour shapes
before laying it in bricks. The method that finds the shapes is a Rust
translation of geometrize-lib, at commit d0f652d
(<https://github.com/Tw1ddle/geometrize-lib>), which is itself based on
Michael Fogleman's Primitive. The translation is
[core/src/canvas/geometrize.rs](core/src/canvas/geometrize.rs); its
module notes list what was translated, what was left out and where it
differs on purpose. The notice below is also at the top of that file.

```text
The MIT License (MIT)

geometrize-lib is copyright (c) 2021 Sam Twidale (https://samcodes.co.uk/)
Originally based on the Primitive library, copyright (c) 2016 Michael Fogleman (https://github.com/fogleman/primitive)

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
```
