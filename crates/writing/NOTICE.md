# Whose the words and drawings are

## Other words

`src/others.txt` has a line for each word: the word, and then what it can mean, with tabs between. Each meaning is its kind,
the other words and an example or a meaning, with `|` between. In `began~begun` the second is for after "have".

It is made from:

- **Open English WordNet 2026** (https://github.com/globalwordnet/english-wordnet), by the Open English WordNet team,
  under the Creative Commons Attribution 4.0 licence (https://creativecommons.org/licenses/by/4.0/). Changed here: only
  everyday words were kept, put in another order, and spelled as in Britain; examples were shortened or left out.
  It is derived from **WordNet 3.1**, copyright Princeton University, under the WordNet licence
  (https://wordnet.princeton.edu/license-and-commercial-use).
- **Harper's thesaurus** (harper-thesaurus 3.2.0, https://github.com/Automattic/harper), under the Apache Licence 2.0
  (https://www.apache.org/licenses/LICENSE-2.0), for words that WordNet does not put together.

For the 1,500 most used words, the language model Claude Haiku chose the other words and wrote simpler examples, from the two
sources above. All of its lists were read through afterwards, and poor offers taken out. For the rest, which words are near
each other was told by the open model bge-m3 (https://huggingface.co/BAAI/bge-m3, MIT).

### WordNet's licence

```
This software and database is being provided to you, the LICENSEE, by
the Open English Wordnet team under the Creative Commons Attribution 4.0
International License (CC-BY 4.0).

Open English Wordnet 2026 Copyright 2026 by the Open English Wordnet team.

Permission to use, copy, modify and distribute this software and
database and its documentation for any purpose and without fee or
royalty is hereby granted, provided that you agree to comply with
the following copyright notice and statements, including the disclaimer,
and that the same appear on ALL copies of the software, database and
documentation, including modifications that you make for internal
use or for distribution.

WordNet 3.1 Copyright 2011 by Princeton University.  All rights reserved.

THIS SOFTWARE AND DATABASE IS PROVIDED "AS IS" AND PRINCETON
UNIVERSITY MAKES NO REPRESENTATIONS OR WARRANTIES, EXPRESS OR
IMPLIED.  BY WAY OF EXAMPLE, BUT NOT LIMITATION, PRINCETON
UNIVERSITY MAKES NO REPRESENTATIONS OR WARRANTIES OF MERCHANT-
ABILITY OR FITNESS FOR ANY PARTICULAR PURPOSE OR THAT THE USE
OF THE LICENSED SOFTWARE, DATABASE OR DOCUMENTATION WILL NOT
INFRINGE ANY THIRD PARTY PATENTS, COPYRIGHTS, TRADEMARKS OR
OTHER RIGHTS.

The name of Princeton University or Princeton may not be used in
advertising or publicity pertaining to distribution of the software
and/or database.  Title to copyright in this software, database and
any associated documentation shall at all times remain with
Princeton University and LICENSEE agrees to preserve same.
```

## What words mean, and the drawings

`src/meanings.txt` is from Penpal (https://penpal.michelli.no): the meanings, the examples and Penpal's own drawings have no
rights reserved (CC0). 252 of the 453 drawings are, or contain, icons from **Tabler Icons** by Paweł Kuna
(https://tabler.io/icons):

```
MIT License

Copyright (c) 2020-2026 Paweł Kuna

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

## Names

`src/names.txt` was chosen with the help of **Wikidata** (https://www.wikidata.org), CC0.

## Forms of words

The rules for spelling and grammar, the dictionary and the forms of verbs are from **Harper**
(https://github.com/Automattic/harper), Apache License 2.0 (https://www.apache.org/licenses/LICENSE-2.0).
