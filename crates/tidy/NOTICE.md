# Whose this is

The model is Erle's own, `erle-cleaner-1`. It is not in this repository and not in what Erle ships:
a computer that needs it fetches it. It is made from:

- **Ettin** (`jhu-clsp/ettin-encoder-32m`), the encoder it starts from. MIT License.
- **Hex's cleanup tagger**, version 3.1
  (https://github.com/anomalyco/hex/releases/tag/model-cleanup-tagger-3). The shape of the model, its
  file and its word pieces are Hex's, and where to put commas, full stops and capitals was learnt
  from it. Hex says it is under the Apache License 2.0
  (https://www.apache.org/licenses/LICENSE-2.0). It was changed: the weights are new.
- **Tatoeba** (https://tatoeba.org), English and Norwegian sentences, CC BY 2.0 FR. Slips and
  corrections were put into them by a script.
- **Disfl-QA** (https://github.com/google-research-datasets/Disfl-QA), Google, CC BY 4.0: the train and
  dev parts. The test part was kept to measure with.
- **Sotto transcript cleanup** (`juanquivilla/sotto-transcript-cleanup`), MIT License.

There is a second model, `erle-typing-1`, which puts typing right. It is Erle's own too. It is not in
this repository; the Android app's build fetches it, and the app carries it. It is made from:

- **Ettin** (`jhu-clsp/ettin-encoder-32m`), as above. MIT License.
- **Tatoeba** (https://tatoeba.org), English and Norwegian sentences, CC BY 2.0 FR. Slips were put into
  them by a script.
- **The Birkbeck spelling error corpus**, collected by Roger Mitton
  (https://titan.dcs.bbk.ac.uk/~ROGER/corpora.html): misspellings people really made. A tenth was kept to
  measure with. It states no licence. The list itself is not in the model's files.
- **Harper's dictionary** (https://github.com/Automattic/harper), Apache License 2.0, to choose which
  words it can write.

Where a comma is missing is learnt apart from it, by `scripts/commas.py`, and is in this repository as
`src/commas.bin`. It is made from what `erle-typing-1` says about:

- **Tatoeba**, English sentences, as above. CC BY 2.0 FR.
- **OpenAssistant Conversations** (`OpenAssistant/oasst1`), the English ones. Apache License 2.0.

This crate is written for Erle. How the cleaner is to be fed, read and run follows Hex's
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
