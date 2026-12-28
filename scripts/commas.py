#!/usr/bin/env python3
"""Makes crates/tidy/src/commas.bin: where a comma is missing, by what erle-typing-1 knows of a line.

Commas are taken out of English that has them, and a small net learns where they were. It is to be
made again when the typing model is another one, and so is OF in commas.rs. Wants numpy, torch and a graphics card.

    cargo build --release -p erle-tidy --example seams
    scripts/commas.py FOLDER MODEL      # the model is in ~/.cache/erle/typing-1

FOLDER has two files, unpacked:
    tatoeba.tsv   https://downloads.tatoeba.org/exports/per_language/eng/eng_sentences.tsv.bz2
    oasst.jsonl   https://huggingface.co/datasets/OpenAssistant/oasst1  (2023-04-12_oasst_ready.messages)
"""
import json, os, random, re, subprocess, sys
import numpy as np
import torch
from torch.nn.functional import binary_cross_entropy_with_logits as loss

SEES, MADE, PARTS, KEPT = 768, 256, 6, .35
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
SEAMS = os.path.join(os.environ.get("CARGO_TARGET_DIR", os.path.join(ROOT, "target")), "release/examples/seams")


def plain(text):
    return text.strip().replace("’", "'").replace("“", '"').replace("”", '"')


def good(text):
    return 2 <= len(text.split()) <= 110 and text[0].isupper() and text[-1] in ".!?" and " ," not in text \
        and not re.search(r"https?:|[@\\_`*#|<>{}\[\]=]|\t|\d,\d", text)


def english(folder):
    said = [plain(line.rstrip("\n").split("\t")[2]) for line in open(f"{folder}/tatoeba.tsv")]
    said = [s for s in said if s and good(s)]
    random.shuffle(said)
    # Half of them with a comma, so that enough are seen, and some of them one after another.
    pool = [s for s in said if "," in s][:26000] + [s for s in said if "," not in s][:26000]
    random.shuffle(pool)
    out = []
    while pool:
        n = random.choice([1, 1, 1, 2, 3])
        out.append(" ".join(pool[:n]))
        del pool[:n]
    longer = []
    for line in open(f"{folder}/oasst.jsonl"):
        one = json.loads(line)
        if one["lang"] == "en" and not one.get("deleted"):
            longer += [p for p in map(plain, one["text"].split("\n")) if len(p.split()) >= 4 and good(p)]
    random.shuffle(longer)
    out += longer[:22000]
    random.shuffle(out)
    return out


def asked(text):
    """The words with commas gone, and for each place: 1 if one was there, 0 if none, - if it is not asked about."""
    words, digits = text.split(), ""
    often = random.choice([.5, 1])
    small = random.random() < .12
    for i, (word, after) in enumerate(zip(words, words[1:] + [""])):
        digit = "0"
        if after and word.endswith(",") and random.random() < often:
            words[i], digit = word[:-1], "1"
        if not re.search(r"[\w']$", words[i]) or not re.match(r"\w", after) or re.sub(r"\W", "", after.lower()) in ("and", "or", "nor"):
            digit = "-"
        digits += "-" if digit == "0" and random.random() > KEPT else digit
    line = " ".join(words)
    return f"{digits}\t{line.lower() if small else line}\n"


def main(folder, model):
    random.seed(11), torch.manual_seed(1)
    lines = [asked(text) for text in english(folder)]
    reading = []
    for n in range(PARTS):
        with open(f"{folder}/{n}.tsv", "w") as part:
            part.writelines(lines[n::PARTS])
        reading.append(subprocess.Popen([SEAMS, model], stdin=open(f"{folder}/{n}.tsv"), stdout=open(f"{folder}/{n}.bin", "wb")))
    if any([one.wait() for one in reading]):
        sys.exit("the model could not be read")
    all = np.concatenate([np.fromfile(f"{folder}/{n}.bin", dtype="<f4").reshape(-1, 1 + SEES) for n in range(PARTS)])
    was, sees = torch.tensor(all[:, 0]).cuda(), torch.tensor(all[:, 1:]).cuda()
    middle, wide = sees.mean(0), sees.std(0) + 1e-5

    first, last = torch.nn.Linear(SEES, MADE), torch.nn.Linear(MADE, 1)
    net = torch.nn.Sequential(torch.nn.Dropout(.1), first, torch.nn.ReLU(), torch.nn.Dropout(.15), last).cuda()
    size, rounds = 2048, 10
    steps = rounds * (len(was) // size)
    by = torch.optim.AdamW(net.parameters(), lr=2e-3, weight_decay=.01)
    pace = torch.optim.lr_scheduler.OneCycleLR(by, 4e-3, total_steps=steps)
    for _ in range(rounds):
        for some in torch.randperm(len(was), device="cuda").split(size)[:len(was) // size]:
            off = loss(net((sees[some] - middle) / wide)[:, 0], was[some], weight=torch.where(was[some] == 0, 1 / KEPT, 1.))
            by.zero_grad(), off.backward(), by.step(), pace.step()

    # The middle and the width go into the weights, and those into a byte each with a scale for a row.
    weights = (first.weight / wide).detach()
    lean = first.bias.detach() - weights @ middle
    scale = weights.abs().max(1).values / 127
    with open(f"{ROOT}/crates/tidy/src/commas.bin", "wb") as out:
        for some in (scale, lean, last.weight[0].detach(), last.bias.detach()):
            out.write(some.cpu().numpy().astype("<f4").tobytes())
        out.write(torch.round(weights / scale[:, None]).cpu().numpy().astype(np.int8).tobytes())


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(*sys.argv[1:])
