
# Determine PKGDATADIR: use build directory for development, install directory for release
pkgdatadir = get_option('prefix') / get_option('datadir') / meson.project_name()

if get_option('buildtype') == 'debug'
  pkgdatadir = meson.project_build_root() / 'src'
endif

gnome = import('gnome')
fs = import('fs')

# Compile Blueprint resources
blp_files = []
foreach line : fs.read('ui-blueprint-resources.in').splitlines()
    if not line.startswith('#') and line.strip() != ''
        blp_files += line
    endif
endforeach

blueprints = custom_target(
  'blueprints',
  input: blp_files,
  output: '.',
  command: [
    find_program('blueprint-compiler'), 
    'batch-compile', 
    '@OUTPUT@', 
    '@CURRENT_SOURCE_DIR@', 
    '@INPUT@'
  ],
)

# Populate the GResource file for the compiled Blueprint files dynamically,
# using the same file list.
ui_files_xml = ''
foreach file : blp_files
    ui_files_xml += '\n    <file compressed="true" preprocess="xml-stripblanks">' + file.replace(
        '.blp',
        '.ui',
    ) + '</file>'
endforeach

ui_resources_xml = configure_file(
    input: 'ui-resources.gresource.xml.in',
    output: 'ui-resources.gresource.xml',
    configuration: {'UI_FILES': ui_files_xml},
)

# Compile the UI files.
ui_resources = gnome.compile_resources(
  'ui-resources',
  ui_resources_xml,
  gresource_bundle: true,
  install: true,
  install_dir: pkgdatadir,
  dependencies: [blueprints, ui_resources_xml],
)

conf = configuration_data()
conf.set_quoted('VERSION', meson.project_version())
conf.set_quoted('GETTEXT_PACKAGE', 'warp-gui')
conf.set_quoted('LOCALEDIR', get_option('prefix') / get_option('localedir'))
conf.set_quoted('PKGDATADIR', pkgdatadir)

configure_file(
    input: 'config.rs.in',
    output: 'config.rs',
    configuration: conf
)

# Copy the config.rs output to the source directory.
run_command(
  'cp',
  meson.project_build_root() / 'src' / 'config.rs',
  meson.project_source_root() / 'src' / 'config.rs',
  check: true
)

cargo_bin  = find_program('cargo')
cargo_opt  = [ '--manifest-path', meson.project_source_root() / 'Cargo.toml' ]
cargo_opt += [ '--target-dir', meson.project_build_root()  / 'src' ]
cargo_env  = [ 'CARGO_HOME=' + meson.project_build_root()  / 'cargo-home' ]

if get_option('buildtype') == 'release'
  cargo_opt += [ '--release' ]
  rust_target = 'release'
else
  rust_target = 'debug'
endif

cargo_build = custom_target(
  'cargo-build',
  build_by_default: true,
  build_always_stale: true,
  output: meson.project_name(),
  console: true,
  install: true,
  install_dir: get_option('bindir'),
  command: [
    'env', cargo_env,
    cargo_bin, 'build',
    cargo_opt, '&&', 'cp', 'src' / rust_target / meson.project_name(), '@OUTPUT@',
  ]
)
