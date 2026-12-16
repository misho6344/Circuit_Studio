# Circuit_Studio

**Circuit_Studio** is a Windows desktop application for creating and simulating electronic circuits.

Built with **C#, Avalonia UI, and .NET 8**.

## Features

- Create and edit electronic circuits.
- Connect electronic components.
- Simulate circuit behavior.
- Analyze DC, AC, and transient responses.
- View waveforms with an integrated oscilloscope.
- Save and open circuit projects.
- Import and export SPICE files.

## Technologies

- C#
- .NET 8
- Avalonia UI

## Requirements

- Windows
- .NET 8 SDK

## Run

```powershell
dotnet restore Schematic.sln
dotnet run --project src/App -c Release
```

## Project Status

Circuit_Studio is currently under development. Some features are experimental or incomplete.

**Goal:** Make electronics easier to design, understand, and simulate.