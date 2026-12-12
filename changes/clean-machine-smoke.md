### Changed

- The Windows build no longer needs the Visual C++ Redistributable.
- Every release is now launched on clean machines before it ships: stock
  Ubuntu, Debian and Fedora with only a desktop runtime, and Windows Server
  2022 and 2025. The tester README lists exactly which Linux libraries the
  game needs, with the install command for Debian, Ubuntu and Fedora.
