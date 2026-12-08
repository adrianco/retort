// Package textutil provides text normalization helpers shared across the
// Brazilian soccer MCP server.
//
// The Kaggle datasets use inconsistent orthography for the same real-world
// entities ("Grêmio" vs "Gremio", "São Paulo" vs "Sao Paulo", "Atlético-MG"
// vs "Atletico Mineiro"). FoldAccents and NormalizeTeam make those variants
// comparable; ParseDate copes with the several date formats present in the
// files.
package textutil

import (
	"strings"
	"unicode"
)

// accentMap covers the accented Latin characters that commonly appear in
// Brazilian Portuguese team, player and place names, plus the most frequent
// accented characters found in foreign club names in the FIFA dataset.
// All values are the LOWER-CASE base form: FoldAccents always lowercases.
var accentMap = map[rune]rune{
	'Á': 'a', 'À': 'a', 'Â': 'a', 'Ã': 'a', 'Ä': 'a', 'Å': 'a',
	'á': 'a', 'à': 'a', 'â': 'a', 'ã': 'a', 'ä': 'a', 'å': 'a',
	'Ç': 'c', 'ç': 'c', 'Ć': 'c', 'ć': 'c', 'Č': 'c', 'č': 'c',
	'É': 'e', 'È': 'e', 'Ê': 'e', 'Ë': 'e', 'Ě': 'e', 'ě': 'e',
	'é': 'e', 'è': 'e', 'ê': 'e', 'ë': 'e',
	'Í': 'i', 'Ì': 'i', 'Î': 'i', 'Ï': 'i',
	'í': 'i', 'ì': 'i', 'î': 'i', 'ï': 'i', 'ı': 'i',
	'Ñ': 'n', 'ñ': 'n', 'Ń': 'n', 'ń': 'n',
	'Ó': 'o', 'Ò': 'o', 'Ô': 'o', 'Õ': 'o', 'Ö': 'o', 'Ø': 'o',
	'ó': 'o', 'ò': 'o', 'ô': 'o', 'õ': 'o', 'ö': 'o', 'ø': 'o',
	'Ú': 'u', 'Ù': 'u', 'Û': 'u', 'Ü': 'u', 'Ů': 'u', 'ů': 'u',
	'ú': 'u', 'ù': 'u', 'û': 'u', 'ü': 'u',
	'Ý': 'y', 'ý': 'y', 'ÿ': 'y', 'Ŷ': 'y', 'ŷ': 'y',
	'Ş': 's', 'ş': 's', 'Š': 's', 'š': 's',
	'Ğ': 'g', 'ğ': 'g',
	'Ł': 'l', 'ł': 'l',
	'Đ': 'd', 'đ': 'd', 'Ð': 'd', 'ð': 'd',
	'Ź': 'z', 'ź': 'z', 'Ž': 'z', 'ž': 'z', 'Ż': 'z', 'ż': 'z',
}

// FoldAccents returns s in lower case with combining marks dropped and common
// accented Latin characters replaced by their base form. It is the canonical
// way to compare names across datasets: FoldAccents("Grêmio") ==
// FoldAccents("Gremio") == "gremio".
func FoldAccents(s string) string {
	var b strings.Builder
	b.Grow(len(s))
	for _, r := range s {
		switch r {
		case 'ß':
			b.WriteString("ss")
			continue
		}
		if rep, ok := accentMap[r]; ok {
			b.WriteRune(rep)
			continue
		}
		if unicode.In(r, unicode.Mn, unicode.Me, unicode.Mc) {
			// Combining mark (input already NFD-decomposed): drop it.
			continue
		}
		b.WriteRune(unicode.ToLower(r))
	}
	return b.String()
}

// StripBOM removes a leading UTF-8 byte order mark, which the FIFA CSV ships
// with.
func StripBOM(s string) string {
	return strings.TrimPrefix(s, "\ufeff")
}
