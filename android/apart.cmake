# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre

# A build to try beside the installed Sioul (docs/building.md, "Trying the
# window"): the package's sources copied, with an application id and a name of
# their own. Android then holds it for another app: its own data, empty at
# first, its own keys, its own permissions. It neither replaces the installed
# Sioul nor reads anything of it. Java's and Rust's names of classes and
# actions stay Sioul's: they are told apart by the application they belong to.
#
# A text to change that is no longer there stops the build: half apart, a
# trial would reach the installed Sioul.
function(sioul_package_apart from into)
    file(GLOB_RECURSE files RELATIVE "${from}" CONFIGURE_DEPENDS "${from}/*")
    foreach(file IN LISTS files)
        if(NOT file MATCHES "^assets/licenses/")
            configure_file("${from}/${file}" "${into}/${file}" COPYONLY)
        endif()
    endforeach()
    _sioul_apart_change("${from}" "${into}" "build.gradle"
        "    defaultConfig {\n"
        "    defaultConfig {\n        applicationId = \"com.aurelienpierre.sioul.trial\"\n")
    _sioul_apart_change("${from}" "${into}" "AndroidManifest.xml"
        "android:label=\"Sioul\"" "android:label=\"Sioul trial\""
        # A permission belongs to the application that first declares it.
        "com.aurelienpierre.sioul.permission." "com.aurelienpierre.sioul.trial.permission.")
    _sioul_apart_change("${from}" "${into}" "src/com/aurelienpierre/sioul/SecurityKeyLink.java"
        "com.aurelienpierre.sioul.permission." "com.aurelienpierre.sioul.trial.permission.")
    _sioul_apart_change("${from}" "${into}" "res/xml/sioul_shortcuts.xml"
        "android:targetPackage=\"com.aurelienpierre.sioul\"" "android:targetPackage=\"com.aurelienpierre.sioul.trial\"")
endfunction()

# The file FROM/FILE written in INTO with each text changed for the one after it.
function(_sioul_apart_change from into file)
    set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${from}/${file}")
    file(READ "${from}/${file}" text)
    math(EXPR last "${ARGC} - 1")
    foreach(at RANGE 3 ${last} 2)
        math(EXPR next "${at} + 1")
        string(FIND "${text}" "${ARGV${at}}" found)
        if(found EQUAL -1)
            message(FATAL_ERROR "android/apart.cmake: ${file} no longer says ${ARGV${at}}")
        endif()
        string(REPLACE "${ARGV${at}}" "${ARGV${next}}" text "${text}")
    endforeach()
    file(WRITE "${into}/${file}" "${text}")
endfunction()
