#!/bin/sh
set -eu
cd "$(dirname "$0")"
export PATH="$HOME/.blood/bin:$PATH"
mkdir -p .blood
blood build tokenbroken.gtk.main -o .blood/native
blood build tokenbroken.main -o tokenbroken
