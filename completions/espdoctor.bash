_espdoctor() {
  local words
  if (( COMP_CWORD == 1 )); then words="detect info diagnose monitor analyze-log live analyze-project gpio boards components component wiring project-doctor active profiles simulate firmware crash-analyze backtrace elf-info memory-map partitions build-inspect debug debug-report signal decode power probe correlate doctor --help --version"
  elif (( COMP_CWORD == 2 )); then
    case ${COMP_WORDS[1]} in
      doctor) words="--verbose --json" ;;
      signal) words="inspect import analyze waveform" ;;
      decode) words="uart i2c spi" ;;
      simulate) words="list run crash signal" ;;
      firmware) words="list doctor build instructions inspect" ;;
      probe) words="doctor list capabilities" ;;
      power) words="analyze" ;;
      active) words="connect info memory monitor i2c-scan sensor-test gpio-input" ;;
      partitions) words="inspect" ;;
      debug) words="doctor targets plan" ;;
      *) return ;;
    esac
  else return; fi
  mapfile -t COMPREPLY < <(compgen -W "$words" -- "${COMP_WORDS[COMP_CWORD]}")
}
complete -o default -F _espdoctor espdoctor
