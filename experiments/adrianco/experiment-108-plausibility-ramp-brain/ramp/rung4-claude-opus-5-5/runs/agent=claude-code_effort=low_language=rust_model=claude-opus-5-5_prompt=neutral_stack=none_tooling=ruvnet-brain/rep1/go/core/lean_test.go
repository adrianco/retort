package core

import (
	"bufio"
	"bytes"
	"os/exec"
	"strconv"
	"strings"
	"testing"
)

// TestLeanModelTables compares Go with the Lean model's executable.
func TestLeanModelTables(t *testing.T) {
	out, err := exec.Command("lean", "--run", "../../spec/lean/Plausibility.lean").Output()
	if err != nil {
		t.Skipf("lean unavailable: %v", err)
	}
	sc := bufio.NewScanner(bytes.NewReader(out))
	n := 0
	for sc.Scan() {
		w := strings.Fields(sc.Text())
		a := make([]uint64, len(w)-1)
		for i := range a {
			a[i], _ = strconv.ParseUint(w[i+1], 10, 64)
		}
		switch w[0] {
		case "confidence":
			if uint64(Confidence(uint16(a[0]))) != a[1] {
				t.Fatal(sc.Text())
			}
		case "rung":
			if uint64(RungTarget(uint32(a[0]), uint32(a[1]))) != a[2] {
				t.Fatal(sc.Text())
			}
		}
		n++
	}
	if n != 4096+4*140 {
		t.Fatalf("%d lines", n)
	}
}
