# Whose this is

The model is Hex's cleanup tagger, version 3.1, from
https://github.com/anomalyco/hex/releases/tag/model-cleanup-tagger-3. It is not in this repository
and not in what Erle ships: a computer that needs it fetches it from there. Hex says it is its own
model, made from an open encoder, and that the encoder is under the Apache License 2.0
(https://www.apache.org/licenses/LICENSE-2.0).

This crate is written for Erle. How the model is to be fed, read and run follows Hex's
`docs/cleanup-v3-runtime.md` and the code in its `src/dictation/cleanup`, which is under this licence:

MIT License

Copyright (c) 2026 Christopher Langton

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
