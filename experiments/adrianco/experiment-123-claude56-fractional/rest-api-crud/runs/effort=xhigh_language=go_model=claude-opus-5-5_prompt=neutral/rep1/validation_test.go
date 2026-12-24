package main

import (
	"strings"
	"testing"
)

func TestValidate(t *testing.T) {
	const maxYear = 2027
	tests := []struct {
		name       string
		in         BookInput
		wantFields []string
	}{
		{"minimal valid", BookInput{Title: "Dune", Author: "Frank Herbert"}, nil},
		{"fully populated", BookInput{Title: "Dune", Author: "Frank Herbert", Year: intPtr(1965), ISBN: "978-0441013593"}, nil},
		{"year at max", BookInput{Title: "T", Author: "A", Year: intPtr(maxYear)}, nil},
		{"year at min", BookInput{Title: "T", Author: "A", Year: intPtr(minYear)}, nil},
		{"missing title", BookInput{Author: "A"}, []string{"title"}},
		{"missing author", BookInput{Title: "T"}, []string{"author"}},
		{"missing both", BookInput{}, []string{"title", "author"}},
		{"year past max", BookInput{Title: "T", Author: "A", Year: intPtr(maxYear + 1)}, []string{"year"}},
		{"year below min", BookInput{Title: "T", Author: "A", Year: intPtr(minYear - 1)}, []string{"year"}},
		{"title too long", BookInput{Title: strings.Repeat("a", maxTitleLen+1), Author: "A"}, []string{"title"}},
		{"title at limit counts runes not bytes", BookInput{Title: strings.Repeat("日", maxTitleLen), Author: "A"}, nil},
		{"author too long", BookInput{Title: "T", Author: strings.Repeat("a", maxAuthorLen+1)}, []string{"author"}},
		{"bad isbn", BookInput{Title: "T", Author: "A", ISBN: "abc"}, []string{"isbn"}},
	}
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			errs := tt.in.validate(maxYear)
			if len(tt.wantFields) == 0 {
				if errs != nil {
					t.Fatalf("validate() = %v, want nil", errs)
				}
				return
			}
			if len(errs) != len(tt.wantFields) {
				t.Errorf("validate() = %v, want keys %v", errs, tt.wantFields)
			}
			for _, f := range tt.wantFields {
				if errs[f] == "" {
					t.Errorf("validate() = %v, missing %q", errs, f)
				}
			}
		})
	}
}

func TestNormalize(t *testing.T) {
	in := BookInput{Title: "  Dune\t", Author: "\nFrank Herbert ", ISBN: " 9780441013593 "}
	in.normalize()
	if in.Title != "Dune" || in.Author != "Frank Herbert" || in.ISBN != "9780441013593" {
		t.Errorf("normalize() = %+v", in)
	}

	blank := BookInput{Title: "   ", Author: "\t"}
	blank.normalize()
	if errs := blank.validate(2027); errs["title"] == "" || errs["author"] == "" {
		t.Errorf("whitespace-only fields should be reported as missing, got %v", errs)
	}
}

func TestValidISBNFormat(t *testing.T) {
	tests := []struct {
		isbn string
		want bool
	}{
		{"0441013597", true},
		{"0-441-01359-7", true},
		{"080442957X", true},
		{"080442957x", true},
		{"9780441013593", true},
		{"978-0-441-01359-3", true},
		{"978 0 441 01359 3", true},
		{"", false},
		{"123", false},
		{"044101359", false},       // 9 digits
		{"04410135977", false},     // 11 digits
		{"X441013597", false},      // X only allowed as the ISBN-10 check character
		{"978044101359X", false},   // ISBN-13 has no X check character
		{"97804410135931", false},  // 14 digits
		{"ISBN 0441013597", false}, // prefix not accepted
		{"０４４１０１３５９７", false},      // full-width digits
	}
	for _, tt := range tests {
		if got := validISBNFormat(tt.isbn); got != tt.want {
			t.Errorf("validISBNFormat(%q) = %v, want %v", tt.isbn, got, tt.want)
		}
	}
}
