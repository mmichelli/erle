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

There is a second model, `erle-typing-2`, which puts typing right. It is Erle's own too, and Penpal
(https://penpal.michelli.no) uses it as well. It is not in this repository; the Android app's build
fetches it, and the app carries it. It is made from:

- **Ettin** (`jhu-clsp/ettin-encoder-68m`), the encoder it starts from. MIT License.
- **C4_200M** (https://github.com/google-research-datasets/C4_200M-synthetic-dataset-for-grammatical-error-correction),
  Google, CC BY 4.0: sentences with mistakes put into them.
- **Tatoeba** (https://tatoeba.org), CC BY 2.0 FR.
- **OpenAssistant Conversations** (`OpenAssistant/oasst1`), the English ones. Apache License 2.0.
- **The Birkbeck spelling error corpus.** The collection was assembled, put into computer-readable form,
  and documented by Roger Mitton as part of his PhD project at Birkbeck College, University of London,
  1984-86 (https://titan.dcs.bbk.ac.uk/~ROGER/corpora.html). Misspellings people really made. The list
  itself is not in the model's files.
- **CORYL**, University of Bergen, CC BY 4.0: English texts by Norwegian pupils. No pupil's text is in
  the model's files.
- **The CMU Pronouncing Dictionary** (https://github.com/cmusphinx/cmudict), BSD: which words sound alike.
- **A list of typos, misspellings and homophones** shared by guychuk
  (https://huggingface.co/datasets/guychuk/typos-misspellings-homophones-dataset). It states no licence.
  The list itself is not in the model's files.
- **Everyday messages with mistakes in them**, written for this by the language model Gemma on our own computer.
- **Harper's dictionary** (https://github.com/Automattic/harper), Apache License 2.0.

It finds commas itself. The first one, `erle-typing-1`, did not: where a comma is missing was learnt
apart from it by `scripts/commas.py`, from Tatoeba and OpenAssistant Conversations, and is in this
repository as `src/commas.bin`. That is used only with a model of the first kind.

The names of shops, people and things in `crates/writing/src/names.txt` were chosen with the help of
**Wikidata** (https://www.wikidata.org), CC0.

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
