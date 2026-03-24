#!/usr/bin/bash
export ROOT=$PWD

runbuild() {
  local cur_dir=$PWD
  local folder_name="build${1}"
  shift
  rm -Rf $cur_dir/$folder_name
  mkdir $cur_dir/$folder_name
  cd $folder_name
  cmake --preset $@ ..
  make -j 4
  cd $cur_dir
}

runbuild jyetech normal
runbuild fnirsi fnirsi
runbuild gd32f3 gd32f3
