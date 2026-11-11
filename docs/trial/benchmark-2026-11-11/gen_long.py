#!/usr/bin/env python3
"""Generate a deterministic long article (no LaTeX special characters)."""
import sys

WORDS = """the of and to in a is that for it as was with be by on not he i this are or his from at which but have an they you were her she there her his one all we can if will would what so up out about who get which when make time see him into no way could people my than first water been call who oil its now find long down day did get come made may part over new sound take only little work know place year live me back give most very after thing our just name good sentence man think say great where help through much before line right too mean old any same tell boy follow came want show also around form three small set put end does another well large must big even such because turn here why ask went men read need land different home us move try kind hand picture again change off play spell air away animal house point page letter mother answer found study still learn should america world every near add food between own below country plant last school father keep tree never start city earth eye light thought head under story saw left dont few while along might close something seem next hard open example begin life always those both paper together got group often run important until children side feet car mile night walk white sea began grow took river four carry state once book hear stop without second later miss idea enough eat face watch far really almost let above girl sometimes mountain cut young talk soon list song being leave family it""".split()

def lcg(state):
    return (state * 6364136223846793005 + 1442695040888963407) & ((1 << 64) - 1)

def main(path, paragraphs=380):
    state = 20261111
    out = ["\\documentclass[11pt]{article}", "\\begin{document}"]
    for p in range(paragraphs):
        if p % 25 == 0:
            n = p // 25 + 1
            out.append("\\section{Section %d}" % n)
        state = lcg(state)
        nwords = 50 + (state >> 33) % 21  # 50..70
        words = []
        for _ in range(nwords):
            state = lcg(state)
            r = (state >> 33) % 100
            if r < 3:
                words.append("internationalization")
            elif r < 6:
                words.append("uncharacteristically")
            elif r < 8:
                words.append("state-of-the-art")
            elif r < 10:
                words.append("well-known")
            elif r < 12:
                words.append("counterrevolutionaries")
            else:
                words.append(WORDS[(state >> 17) % len(WORDS)])
        out.append(" ".join(words) + ".")
    out.append("\\end{document}")
    with open(path, "w", encoding="ascii") as f:
        f.write("\n".join(out) + "\n")

if __name__ == "__main__":
    main(sys.argv[1])
