// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]

use flatpak_sandbox_management::{parse_permissions, permission_risks};

#[test]
fn permission_risks_flags_broad_host_access() {
    // Arrange
    let perms_txt = "[Context]\nfilesystems=host;\nshared=network;\n";

    // Act
    let perms = parse_permissions(perms_txt);
    let risks = permission_risks(&perms);

    // Assert
    assert!(!risks.is_empty());
}
